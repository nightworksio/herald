//! A repository's CODEOWNERS file, read as its forge reads it, and the
//! owners and GitLab sections the paths a pull request changes fall to
//! (ADR-0073).

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_codeowners::{Forge, Limits, Owner, Rule, Section};
use serde::{Deserialize, Serialize};

use super::area::{Area, AreaKind, MOST_AREAS, unnamed};
use super::{Changed, MOST_AREA_PATH};
use crate::Size;

mod kept;
mod line;

pub use kept::{CodeownersKey, KEPT_CODEOWNERS, KeptCodeowners};
pub use line::CodeOwner;

/// The most bytes of a CODEOWNERS file herald reads: GitHub's own limit,
/// past which GitHub does not read the file either.
pub const MOST_CODEOWNERS: usize = 3 * Size::MIB;

/// The most bytes of a CODEOWNERS file a source reads where its
/// `most_codeowners` is absent.
pub const MOST_CODEOWNERS_READ: usize = 128 * Size::KIB;

/// The most distinct GitLab top-level `@name`s of one file looked up as a
/// group or a person: each costs up to two requests the first time a
/// source meets it, and a name past it is an area of kind name.
pub const MOST_CODEOWNERS_LOOKUPS: usize = 50;

/// The branch a repository's CODEOWNERS file is read at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CodeownersRef {
    /// The branch the pull request merges into.
    Base,
    /// The repository's default branch.
    Default,
}

/// The most lines of a CODEOWNERS file herald reads: each line is matched
/// against every changed path of every pull request read.
pub const MOST_CODEOWNERS_LINES: usize = 4000;

/// The most owners one line names, each of them a possible area.
pub const MOST_LINE_OWNERS: usize = 100;

/// The most bytes one Forgejo line's pattern compiles to: a short pattern
/// can still grow large, by a counted repetition such as `a{1000}` or a
/// Unicode class such as `\p{L}`.
pub const MOST_RULE_COMPILED: usize = 256 * Size::KIB;

/// The most bytes a Forgejo file's patterns compile to together.
pub const MOST_RULES_COMPILED: usize = 16 * Size::MIB;

/// Which forge's CODEOWNERS a file is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dialect {
    /// GitHub: gitignore-style patterns, the last matching line winning.
    GitHub,
    /// GitLab: `fnmatch` patterns in sections, the last matching entry of
    /// each section winning, and `!` exempting a path from its section.
    GitLab,
    /// Forgejo and Gitea: Go regular expressions, every matching line
    /// applying, and `!` applying to each path the expression does not
    /// match.
    Forgejo,
}

/// A line herald does not read, and why: it matches no path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The line's number, from 1.
    pub line: usize,
    /// Why it is not read.
    pub why: String,
}

/// The owners and named GitLab sections some paths fall to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Owned {
    /// Each owner a line the paths fall to names.
    pub owners: BTreeSet<CodeOwner>,
    /// Each GitLab section one of the paths falls in whose name can name an
    /// area: never the section before any heading.
    pub sections: BTreeSet<String>,
}

/// A CODEOWNERS file as herald read it, through `lunarlight_codeowners`:
/// the text it read, the lines its forge reads and the lines it skips.
/// Made only by [`Codeowners::read`], [`Codeowners::within`] and
/// [`Codeowners::longer`].
#[derive(Debug)]
pub struct Codeowners {
    dialect: Dialect,
    text: Option<String>,
    read: Option<lunarlight_codeowners::Codeowners>,
    skipped: Vec<Skipped>,
    refused: Option<String>,
}

/// The bounds a file is read within: a path is matched only up to
/// [`MOST_AREA_PATH`] characters.
const LIMITS: Limits = Limits::new()
    .bytes(MOST_CODEOWNERS)
    .lines(MOST_CODEOWNERS_LINES)
    .line_bytes(MOST_CODEOWNERS)
    .owners(MOST_LINE_OWNERS)
    .path_bytes(MOST_AREA_PATH * char::MAX_LEN_UTF8)
    .compiled_line(MOST_RULE_COMPILED)
    .compiled(MOST_RULES_COMPILED);

/// Whether `owner` can name an area.
fn nameable(owner: &Owner) -> bool {
    unnamed(owner.as_str()).is_none()
}

/// The owner `owner` names.
fn owner(owner: &Owner) -> CodeOwner {
    let written = owner.as_str().to_owned();
    match owner {
        Owner::User(_) => CodeOwner::Person(written),
        Owner::Name(_) => CodeOwner::Either(written),
        Owner::Email(_) => CodeOwner::Email(written),
        Owner::Role(_) => CodeOwner::Role(written),
        Owner::Team(_) | Owner::Group(_) => CodeOwner::Team(written),
    }
}

impl Codeowners {
    /// A file of `dialect`'s forge herald reads none of, as `why` says.
    fn refusing(dialect: Dialect, text: Option<String>, why: String) -> Self {
        Self {
            dialect,
            text,
            read: None,
            skipped: Vec::new(),
            refused: Some(why),
        }
    }

    /// The CODEOWNERS file `body`, written for `dialect`'s forge, read
    /// only where it is at most `most.0` bytes and names at most `most.1`
    /// areas.
    #[must_use]
    pub fn within(dialect: Dialect, body: &[u8], most: (usize, usize)) -> Self {
        let (most, most_areas) = most;
        if body.len() > most {
            return Self::longer(dialect, most);
        }
        Self::read(dialect, &String::from_utf8_lossy(body), most_areas)
    }

    /// A file of `dialect`'s forge longer than the `most` bytes its source
    /// reads, refused unread.
    #[must_use]
    pub fn longer(dialect: Dialect, most: usize) -> Self {
        Self::refusing(
            dialect,
            None,
            format!(
                "it is longer than {most} bytes, the most the source reads; raise most_codeowners, at most {MOST_CODEOWNERS}"
            ),
        )
    }

    /// The CODEOWNERS file `text`, written for `dialect`'s forge, read
    /// only where it names at most `most_areas` areas.
    #[must_use]
    pub fn read(dialect: Dialect, text: &str, most_areas: usize) -> Self {
        let forge = match dialect {
            Dialect::GitHub => Forge::GitHub,
            Dialect::GitLab => Forge::GitLab,
            Dialect::Forgejo => Forge::Forgejo,
        };
        let whole = Some(text.to_owned());
        let read = match lunarlight_codeowners::Codeowners::with(forge, text, LIMITS) {
            Ok(read) => read,
            Err(error) => return Self::refusing(dialect, whole, error.to_string()),
        };
        let file = Self {
            dialect,
            text: whole,
            skipped: read
                .skipped()
                .iter()
                .map(|skipped| Skipped {
                    line: skipped.line(),
                    why: skipped.reason().to_string(),
                })
                .collect(),
            read: Some(read),
            refused: None,
        };
        let named = file.named();
        if named > most_areas {
            return Self::refusing(
                dialect,
                file.text,
                format!(
                    "it names {named} areas, and the source reads at most {most_areas}; raise most_areas, at most {MOST_AREAS}"
                ),
            );
        }
        file
    }

    /// Each owner its lines name that can name an area, as written, in
    /// the file's order.
    fn written(&self) -> impl Iterator<Item = &Owner> {
        self.read
            .iter()
            .flat_map(lunarlight_codeowners::Codeowners::rules)
            .flat_map(Rule::owners)
            .filter(|written| nameable(written))
    }

    /// Each GitLab section after the one before any heading, by its index
    /// and name, whose name can name an area.
    fn named_sections(&self) -> impl Iterator<Item = (usize, &str)> {
        self.read
            .iter()
            .flat_map(|read| read.sections().iter().map(Section::name).enumerate())
            .skip(1)
            .filter(|(_, name)| unnamed(name).is_none())
    }

    /// How many distinct areas its lines and sections can name.
    fn named(&self) -> usize {
        let owners = self
            .written()
            .filter(|written| !matches!(written, Owner::Email(_)))
            .map(Owner::as_str);
        let sections = self.named_sections().map(|(_, name)| name);
        owners.chain(sections).collect::<BTreeSet<_>>().len()
    }

    /// Each GitLab top-level `@name` its lines write, once, in the file's
    /// order: what only a lookup tells a group from a person.
    #[must_use]
    pub fn undecided(&self) -> Vec<&str> {
        let mut seen = BTreeSet::new();
        self.written()
            .filter(|written| matches!(written, Owner::Name(_)))
            .map(Owner::as_str)
            .filter(|name| seen.insert(*name))
            .collect()
    }

    /// The areas `owned` names, in name order: each team, group, role and
    /// person, and each section that names an area; never an email; a GitLab `@name` of
    /// the kind `resolved` tells, or of kind name where it tells none
    /// (ADR-0073).
    #[must_use]
    pub fn areas(&self, owned: &Owned, resolved: impl Fn(&str) -> Option<AreaKind>) -> Vec<Area> {
        let owners = owned.owners.iter().filter_map(|owner| {
            let kind = match owner {
                CodeOwner::Team(_) if self.dialect == Dialect::GitLab => AreaKind::Group,
                CodeOwner::Team(_) => AreaKind::Team,
                CodeOwner::Person(_) => AreaKind::Person,
                CodeOwner::Either(name) => resolved(name).unwrap_or(AreaKind::Name),
                CodeOwner::Role(_) => AreaKind::Role,
                CodeOwner::Email(_) => return None,
            };
            Some(Area {
                name: owner.written().to_owned(),
                kind,
            })
        });
        let sections = owned.sections.iter().map(|name| Area {
            name: name.clone(),
            kind: AreaKind::Section,
        });
        owners
            .chain(sections)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// The lines herald skips, in the file's order.
    #[must_use]
    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }

    /// Why herald reads none of the file, where it does not: then no path
    /// falls to any owner.
    #[must_use]
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    /// The owners and named sections any of `changed`'s paths falls to:
    /// none where its paths were not read. A path longer than
    /// [`MOST_AREA_PATH`] characters falls to none.
    #[must_use]
    pub fn owning(&self, changed: Option<&Changed>) -> Owned {
        let mut owned = Owned::default();
        let Some(read) = &self.read else {
            return owned;
        };
        let sections: BTreeMap<usize, &str> = self.named_sections().collect();
        for path in changed
            .into_iter()
            .flat_map(|changed| &changed.paths)
            .filter(|path| path.chars().count() <= MOST_AREA_PATH)
        {
            let Ok(ownership) = read.owners(path) else {
                continue;
            };
            for rule in ownership.rules() {
                owned.owners.extend(
                    rule.owners()
                        .iter()
                        .filter(|written| nameable(written))
                        .map(owner),
                );
                if let Some(name) = rule.section().and_then(|at| sections.get(&at)) {
                    owned.sections.insert((*name).to_owned());
                }
            }
        }
        owned
    }
}

#[cfg(test)]
mod tests;
