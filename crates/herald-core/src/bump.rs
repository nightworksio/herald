//! Reading the change a bot's pull request proposes from its title: the
//! package and the version it goes to, so the same bump in every
//! repository is one.

use std::sync::LazyLock;

use lunarlight_version::{Bumps, Evidence, PatternError, Step, Update};
use schemars::JsonSchema;
use serde::Deserialize;

/// The longest title a bump pattern reads, in characters.
const LONGEST_TITLE: usize = 256;

/// A bot herald ships a reader of bump titles for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bumper {
    /// Dependabot: `Bump x from 1 to 2`.
    Dependabot,
    /// Renovate: `Update dependency x to v2`, or `Update x to v2`.
    Renovate,
}

impl Bumper {
    /// Every shipped reader, in the order titles are read by them.
    pub const ALL: [Self; 2] = [Self::Dependabot, Self::Renovate];

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Dependabot => "dependabot",
            Self::Renovate => "renovate",
        }
    }

    /// The patterns it reads titles by, each with or without a
    /// conventional prefix and a trailing note.
    #[must_use]
    pub const fn patterns(self) -> &'static [&'static str] {
        match self {
            Self::Dependabot => &["*bump {package} from {from} to {to}*"],
            Self::Renovate => &[
                "*update dependency {package} to {to}*",
                "*update {package} to {to}*",
            ],
        }
    }
}

/// Every shipped reader's patterns, in the order [`Bumper::ALL`] lists them.
static SHIPPED: LazyLock<Vec<BumpPattern>> = LazyLock::new(|| {
    Bumper::ALL
        .iter()
        .flat_map(|bumper| bumper.patterns())
        .filter_map(|text| BumpPattern::new(text).ok())
        .collect()
});

/// A pattern a bump's title is read by: `{package}` stands for the
/// package, `{from}` for the version it goes from, `{to}` for the version
/// it goes to, `*` for any run of characters, and every other character
/// for itself, ignoring ASCII case. It reads a title up to its
/// [`LONGEST_TITLE`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BumpPattern(lunarlight_version::BumpPattern);

impl BumpPattern {
    /// The pattern `text` writes.
    ///
    /// # Errors
    ///
    /// Where it is longer than a pattern is read, names no `{package}`, a
    /// placeholder twice, or one herald does not know.
    pub fn new(text: &str) -> Result<Self, PatternError> {
        lunarlight_version::BumpPattern::new(text).map(Self)
    }

    /// The pattern, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The bump `title` names, where the whole of it matches.
    #[must_use]
    pub fn read(&self, title: &str) -> Option<Bump> {
        self.moved(title).map(|moved| moved.bump)
    }

    /// The bump `title` names and the version it goes from, where the
    /// whole of it matches.
    #[must_use]
    pub fn moved(&self, title: &str) -> Option<Moved> {
        let end = title
            .char_indices()
            .nth(LONGEST_TITLE)
            .map_or(title.len(), |(at, _)| at);
        let read = self.0.read(title.get(..end)?)?;
        Some(Moved {
            bump: Bump {
                package: read.package,
                to: read.to,
            },
            from: read.from,
        })
    }
}

/// The same change a bot proposes in each repository: a package, and the
/// version it goes to where the title names one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bump {
    /// The package, as the title names it.
    pub package: String,
    /// The version it goes to.
    pub to: Option<String>,
}

/// How far a bump moves its package: the first part of its version that
/// changes, of major, minor and patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum BumpSize {
    /// The patch part.
    Patch,
    /// The minor part.
    Minor,
    /// The major part.
    Major,
}

impl BumpSize {
    /// Its name, as the config writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        }
    }

    /// The size of a move by `step`: none for one of no major, minor or
    /// patch part.
    const fn stepped(step: Step) -> Option<Self> {
        match step {
            Step::Major => Some(Self::Major),
            Step::Minor => Some(Self::Minor),
            Step::Patch => Some(Self::Patch),
            _ => None,
        }
    }

    /// The size of a move from `from` to `to`: none where either is not a
    /// version of one to three dot-separated numbers, or they are one.
    #[must_use]
    pub fn of(from: &str, to: &str) -> Option<Self> {
        let parts = |text: &str| -> Option<[u64; 3]> {
            let mut parts = [0; 3];
            let mut read = text.split('.');
            for part in &mut parts {
                if let Some(text) = read.next() {
                    *part = text
                        .bytes()
                        .all(|byte| byte.is_ascii_digit())
                        .then(|| text.parse().ok())??;
                }
            }
            read.next().is_none().then_some(parts)
        };
        let (from, to) = (parts(from)?, parts(to)?);
        let changed = from.iter().zip(to).position(|(from, to)| *from != to)?;
        [Self::Major, Self::Minor, Self::Patch]
            .get(changed)
            .copied()
    }
}

/// A bump read with the version it goes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    /// The bump.
    pub bump: Bump,
    /// The version it goes from, where the title names it.
    pub from: Option<String>,
}

impl Moved {
    /// How far it moves its package, where both versions are read and are
    /// versions.
    #[must_use]
    pub fn size(&self) -> Option<BumpSize> {
        BumpSize::of(self.from.as_deref()?, self.bump.to.as_deref()?)
    }
}

/// A package a pull request bumps, and how far, where that is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bumped {
    /// The package.
    pub package: String,
    /// How far it moves; none where that is not read.
    pub size: Option<BumpSize>,
}

impl From<&Moved> for Bumped {
    fn from(moved: &Moved) -> Self {
        Self {
            package: moved.bump.package.clone(),
            size: moved.size(),
        }
    }
}

impl From<&Update> for Bumped {
    fn from(update: &Update) -> Self {
        Self {
            package: update.bump.package.clone(),
            size: sized(update),
        }
    }
}

/// How far `update` moves its package: the larger of the step the metadata's
/// `update-type` names and the one its versions make. None where the
/// metadata names the package and no step of it, or where the message's text
/// and its metadata name different versions; a package the text alone names
/// moves as its versions do.
fn sized(update: &Update) -> Option<BumpSize> {
    let said = update.semver_step().and_then(BumpSize::stepped);
    let read = update.bump.size().and_then(BumpSize::stepped);
    match update.evidence {
        Evidence::TextOverMetadata => None,
        Evidence::Text if update.update_type.is_none() => read,
        _ => said.max(said.and(read)),
    }
}

/// The line Dependabot opens its commit metadata with.
const UPDATED: &str = "updated-dependencies:";

/// The packages a pull request bumps, `titled` those its title names and
/// `message` its head commit's: every package a message with Dependabot's
/// metadata names, each with its size where that is known, and otherwise
/// `titled`. None where such a message is not read whole, as a package it
/// leaves out is one no rule judges.
#[must_use]
pub fn proposed(message: &str, titled: Option<Vec<Bumped>>) -> Option<Vec<Bumped>> {
    if !message.lines().any(|line| line.trim() == UPDATED) {
        return titled;
    }
    let bumps = Bumps::read(message).filter(Bumps::complete)?;
    Some(bumps.updates.iter().map(Bumped::from).collect())
}

/// The bump and its start `title` names by the first of `own` that reads
/// it, then by herald's shipped readers.
#[must_use]
pub fn read_moved(own: &[BumpPattern], title: &str) -> Option<Moved> {
    own.iter()
        .chain(SHIPPED.iter())
        .find_map(|pattern| pattern.moved(title))
}

/// The bump `title` names by the first of `patterns` that reads it.
#[must_use]
pub fn bumped(patterns: &[BumpPattern], title: &str) -> Option<Bump> {
    patterns.iter().find_map(|pattern| pattern.read(title))
}

/// The bump `title` names by the first of `own` that reads it, then by
/// herald's shipped readers.
#[must_use]
pub fn read_bump(own: &[BumpPattern], title: &str) -> Option<Bump> {
    bumped(own, title).or_else(|| bumped(&SHIPPED, title))
}

#[cfg(test)]
mod tests;
