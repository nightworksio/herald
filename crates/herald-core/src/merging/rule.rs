//! A rule that queues a pull request: the facts herald reads of each open
//! pull request into a queue's branch, judged against what the rule asks,
//! the rule's `not` leaving out what it takes (ADR-0124).

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::Duration;
use crate::bump::{BumpSize, Bumped};
use crate::glob::Glob;
use crate::queue::Areas;

/// The most globs one of a rule's lists holds, each matched against every
/// author, package or changed path it reads.
pub const MOST_RULE_GLOBS: usize = 100;

/// The most characters one of a rule's globs holds.
pub const MOST_RULE_GLOB: usize = 256;

/// The most characters a rule's name holds, as an entry's `entered_by`
/// writes it.
pub const MOST_RULE_NAME: usize = 128;

/// The checks a rule asks of a pull request's head.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Checks {
    /// Every check the queue counts is green, as a step proves it
    /// (ADR-0087 decision 9).
    Green,
}

/// The labels a rule asks of a pull request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Labels {
    /// Labels any one of which it holds; any where none is given.
    #[serde(default)]
    pub any: Vec<String>,
    /// Labels none of which it holds.
    #[serde(default)]
    pub none: Vec<String>,
}

/// A rule as the config writes it: what it asks of a pull request, and
/// its `not`, written as it is, leaving out what that takes.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleFile {
    /// Its name, as an entry's `entered_by` writes it: `rule:<name>`.
    /// Not written in a `not`.
    pub name: Option<String>,
    /// Globs the author's login matches one of, ignoring case: `*` for any
    /// run of characters, `[[]` for a `[`.
    #[serde(default)]
    pub authors: Vec<String>,
    /// Whether the author's account is one the forge marks as a bot.
    pub bot: Option<bool>,
    /// The sizes of bump it takes, of "patch", "minor" and "major", read
    /// from the title by the bump patterns' `{from}` and `{to}`, or from
    /// Dependabot's commit metadata; a grouped bump is its largest
    /// member's size, and a bump of unknown size is never taken.
    #[serde(default)]
    pub bump: Vec<BumpSize>,
    /// Globs every package the pull request bumps matches one of; a
    /// package not read is never taken.
    #[serde(default)]
    pub packages: Vec<String>,
    /// "green": every check the queue counts on its head is green.
    pub checks: Option<Checks>,
    /// The labels it holds any of, and none of.
    pub labels: Option<Labels>,
    /// Globs every path it changes matches one of; a path list not read
    /// whole is never taken.
    #[serde(default)]
    pub paths: Vec<String>,
    /// Areas of its source every path it changes falls in one of
    /// (ADR-0071); in place of `paths`.
    #[serde(default)]
    pub areas: Vec<String>,
    /// Whether one who holds the queue's `least` role approved its head.
    pub approved: Option<bool>,
    /// How long ago its head arrived, at least.
    pub after: Option<Duration>,
    /// Whether a pull request from a fork may be taken; false where
    /// absent. Not written in a `not`.
    pub forks: Option<bool>,
    /// What leaves out a pull request the rule takes, written as the rule
    /// is, with no `name`, `forks` or `not` of its own.
    pub not: Option<Box<RuleFile>>,
}

/// Where a rule asks a pull request's changed paths to fall.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Within {
    /// Anywhere.
    Anywhere,
    /// In one of these globs.
    Paths(Vec<Glob>),
    /// In one of these areas, by the globs their table gives once the
    /// source's areas are read.
    Areas(Vec<String>, Vec<Glob>),
}

/// What a rule, or its `not`, asks of a pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asks {
    authors: Vec<Glob>,
    bot: Option<bool>,
    bump: Vec<BumpSize>,
    packages: Vec<Glob>,
    checks: Option<Checks>,
    labels: Labels,
    within: Within,
    approved: Option<bool>,
    after: Option<SignedDuration>,
}

/// A rule that queues a pull request: its name, what it asks, what
/// leaves out what it takes, and whether a fork's pull request may be
/// taken.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RuleFile")]
pub struct Rule {
    /// Its name.
    pub name: String,
    asks: Asks,
    not: Option<Asks>,
    forks: bool,
}

/// Who an entry the rule `name` made says made it, and what it says it
/// entered by: `rule:<name>`. No forge's login holds a `:`, so no person
/// is named so (ADR-0078).
#[must_use]
pub fn ruled_by(name: &str) -> String {
    format!("rule:{name}")
}

/// The costly facts a rule reads, beyond those a pull request's listing
/// gives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Needs {
    /// Its changed paths.
    pub paths: bool,
    /// Its head's checks.
    pub checks: bool,
    /// The packages it bumps.
    pub bumps: bool,
    /// Its approvals.
    pub approved: bool,
    /// When its head arrived.
    pub arrived: bool,
}

impl Needs {
    /// What it and `other` read.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self {
            paths: self.paths || other.paths,
            checks: self.checks || other.checks,
            bumps: self.bumps || other.bumps,
            approved: self.approved || other.approved,
            arrived: self.arrived || other.arrived,
        }
    }
}

/// What herald read of a pull request to judge a rule by: each fact none
/// where it was not read, or not read whole.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// Its author's login.
    pub author: Option<String>,
    /// Whether its author's account is one the forge marks as a bot.
    pub bot: Option<bool>,
    /// Whether its head is on a fork.
    pub fork: Option<bool>,
    /// The labels it holds.
    pub labels: Vec<String>,
    /// The packages it bumps, each with how far.
    pub bumps: Option<Vec<Bumped>>,
    /// Every path it changes.
    pub paths: Option<Vec<String>>,
    /// Whether every check the queue counts on its head is green.
    pub green: Option<bool>,
    /// Whether one who holds the queue's least role approved its head.
    pub approved: Option<bool>,
    /// When its head arrived.
    pub arrived: Option<Timestamp>,
}

/// `globs` compiled, at most [`MOST_RULE_GLOBS`] of at most
/// [`MOST_RULE_GLOB`] characters each, named `key` where one is refused.
fn compiled(key: &str, globs: &[String]) -> Result<Vec<Glob>, String> {
    if globs.len() > MOST_RULE_GLOBS {
        return Err(format!(
            "{key} holds {} globs, and at most {MOST_RULE_GLOBS} are read; give fewer",
            globs.len()
        ));
    }
    globs
        .iter()
        .map(|glob| {
            if glob.chars().count() > MOST_RULE_GLOB {
                return Err(format!(
                    "a glob of {key} is longer than {MOST_RULE_GLOB} characters; shorten it"
                ));
            }
            Glob::new(glob).map_err(|error| format!("{key}: {error}"))
        })
        .collect()
}

impl Asks {
    /// What `file` asks, its globs compiled.
    fn of(file: &RuleFile) -> Result<Self, String> {
        if !file.paths.is_empty() && !file.areas.is_empty() {
            return Err(
                "a rule names paths or areas, not both; keep the one its changed paths are judged by"
                    .to_owned(),
            );
        }
        let within = match (compiled("paths", &file.paths)?, &file.areas) {
            (paths, _) if !paths.is_empty() => Within::Paths(paths),
            (_, areas) if !areas.is_empty() => Within::Areas(areas.clone(), Vec::new()),
            _ => Within::Anywhere,
        };
        Ok(Self {
            authors: compiled("authors", &file.authors)?,
            bot: file.bot,
            bump: file.bump.clone(),
            packages: compiled("packages", &file.packages)?,
            checks: file.checks,
            labels: file.labels.clone().unwrap_or_default(),
            within,
            approved: file.approved,
            after: file.after.map(|after| after.0),
        })
    }

    /// Whether it asks nothing.
    fn empty(&self) -> bool {
        self.authors.is_empty()
            && self.bot.is_none()
            && self.bump.is_empty()
            && self.packages.is_empty()
            && self.checks.is_none()
            && self.labels == Labels::default()
            && self.within == Within::Anywhere
            && self.approved.is_none()
            && self.after.is_none()
    }

    /// The costly facts it reads.
    const fn needs(&self) -> Needs {
        Needs {
            paths: !matches!(self.within, Within::Anywhere),
            checks: self.checks.is_some(),
            bumps: !self.bump.is_empty() || !self.packages.is_empty(),
            approved: self.approved.is_some(),
            arrived: self.after.is_some(),
        }
    }

    /// Whether `facts` hold all it asks as of `now`, its checks and its
    /// head's age only where `gated`: none where a fact it asks was not
    /// read, unless another it asks does not hold.
    fn judged(&self, facts: &Facts, now: Timestamp, gated: bool) -> Option<bool> {
        let judged = [
            (!self.authors.is_empty()).then(|| {
                let author = facts.author.as_deref()?;
                Some(self.authors.iter().any(|glob| glob.matches(author)))
            }),
            self.bot.map(|bot| facts.bot.map(|held| held == bot)),
            (!self.bump.is_empty()).then(|| Some(self.bump.contains(&size(facts)?))),
            (!self.packages.is_empty()).then(|| {
                let bumps = facts.bumps.as_deref().filter(|bumps| !bumps.is_empty())?;
                Some(bumps.iter().all(|bumped| {
                    self.packages
                        .iter()
                        .any(|glob| glob.matches(&bumped.package))
                }))
            }),
            self.checks
                .filter(|_| gated)
                .map(|Checks::Green| facts.green),
            Some(Some(labelled(&self.labels, &facts.labels))),
            Some(self.within(facts)),
            self.approved
                .map(|approved| facts.approved.map(|held| held == approved)),
            self.after.filter(|_| gated).map(|after| {
                let arrived = facts.arrived?;
                Some(now.duration_since(arrived) >= after)
            }),
        ];
        let mut unread = false;
        for fact in judged.into_iter().flatten() {
            match fact {
                Some(false) => return Some(false),
                None => unread = true,
                Some(true) => {}
            }
        }
        (!unread).then_some(true)
    }

    /// Whether every path `facts` read falls where it asks: always where it
    /// asks for anywhere, and none where they were not read whole, or none
    /// were read.
    fn within(&self, facts: &Facts) -> Option<bool> {
        let globs = match &self.within {
            Within::Anywhere => return Some(true),
            Within::Paths(globs) | Within::Areas(_, globs) => globs,
        };
        let paths = facts.paths.as_deref().filter(|paths| !paths.is_empty())?;
        Some(
            paths
                .iter()
                .all(|path| globs.iter().any(|glob| glob.matches(path))),
        )
    }
}

/// Whether `held` holds one of `labels`' any, where it names any, and none
/// of its none.
fn labelled(labels: &Labels, held: &[String]) -> bool {
    (labels.any.is_empty() || labels.any.iter().any(|label| held.contains(label)))
        && !labels.none.iter().any(|label| held.contains(label))
}

/// The size of the bumps `facts` read: the largest member's, none where
/// none was read or any member's size is unknown.
fn size(facts: &Facts) -> Option<BumpSize> {
    let bumps = facts.bumps.as_deref().filter(|bumps| !bumps.is_empty())?;
    bumps
        .iter()
        .map(|bumped| bumped.size)
        .collect::<Option<Vec<BumpSize>>>()?
        .into_iter()
        .max()
}

impl TryFrom<RuleFile> for Rule {
    type Error = String;

    fn try_from(file: RuleFile) -> Result<Self, String> {
        let name = file.name.clone().unwrap_or_default();
        if name.trim().is_empty() || name.trim() != name || name.chars().count() > MOST_RULE_NAME {
            return Err(format!(
                "a rule is named, without padding and in at most {MOST_RULE_NAME} characters, such as name = \"upgrades\""
            ));
        }
        let asks = Asks::of(&file)?;
        if asks.empty() {
            return Err(format!(
                "the rule \"{name}\" asks nothing of a pull request, so it would queue every one; narrow it, such as by authors, bump or labels"
            ));
        }
        let not = match file.not.as_deref() {
            Some(not) if not.name.is_some() || not.forks.is_some() || not.not.is_some() => {
                return Err(format!(
                    "the rule \"{name}\"'s not holds no name, forks or not of its own"
                ));
            }
            Some(not) => {
                let asks = Asks::of(not)?;
                if asks.empty() {
                    return Err(format!(
                        "the rule \"{name}\"'s not leaves nothing out; narrow it, or remove it"
                    ));
                }
                Some(asks)
            }
            None => None,
        };
        Ok(Self {
            name,
            asks,
            not,
            forks: file.forks.unwrap_or(false),
        })
    }
}

impl Rule {
    /// The areas it names, in its asks and then its `not`.
    #[must_use]
    pub fn areas(&self) -> Vec<&str> {
        [Some(&self.asks), self.not.as_ref()]
            .into_iter()
            .flatten()
            .flat_map(|asks| match &asks.within {
                Within::Areas(names, _) => names.as_slice(),
                Within::Anywhere | Within::Paths(_) => &[],
            })
            .map(String::as_str)
            .collect()
    }

    /// The rule with each area it names read from `areas`.
    ///
    /// # Errors
    ///
    /// Where it names an area `areas` does not.
    pub fn zoned(mut self, areas: Option<&Areas>) -> Result<Self, String> {
        for asks in [Some(&mut self.asks), self.not.as_mut()]
            .into_iter()
            .flatten()
        {
            if let Within::Areas(names, globs) = &mut asks.within {
                *globs = Vec::new();
                for name in names.iter() {
                    let named = areas.and_then(|areas| areas.globs(name)).ok_or_else(|| {
                        format!(
                            "the area \"{name}\" is named by no table of path globs its source gives; name one of its areas, or give paths"
                        )
                    })?;
                    globs.extend(named.iter().cloned());
                }
            }
        }
        Ok(self)
    }

    /// The costly facts it reads.
    #[must_use]
    pub const fn needs(&self) -> Needs {
        let asks = self.asks.needs();
        let Some(not) = &self.not else {
            return asks;
        };
        asks.and(not.needs())
    }

    /// Whether `facts` hold the rule as of `now`: all it asks hold, its
    /// `not` does not, and a fork's pull request is one it may take. A fact
    /// not read never holds it.
    #[must_use]
    pub fn holds(&self, facts: &Facts, now: Timestamp) -> bool {
        self.held(facts, now, true)
    }

    /// Whether `facts` still hold the rule for a pull request it entered,
    /// as of `now`, as [`Rule::holds`] judges it but for its checks and its
    /// head's age: those gate its entry alone, as the queue's own steps
    /// move its head and run its checks again (ADR-0124).
    #[must_use]
    pub fn stands(&self, facts: &Facts, now: Timestamp) -> bool {
        self.held(facts, now, false)
    }

    /// Whether `facts` hold the rule as of `now`, its checks and its head's
    /// age judged only where `gated`.
    fn held(&self, facts: &Facts, now: Timestamp, gated: bool) -> bool {
        let forked = facts.fork.is_none_or(|fork| fork && !self.forks);
        if forked {
            return false;
        }
        let left_out = self.not.as_ref().map(|not| not.judged(facts, now, gated));
        self.asks.judged(facts, now, gated) == Some(true)
            && matches!(left_out, None | Some(Some(false)))
    }

    /// Whether `facts`, some not yet read, may still hold the rule as of
    /// `now`: nothing it asks fails, its `not` does not already hold, and
    /// a fork's pull request is one it may take.
    #[must_use]
    pub fn may_hold(&self, facts: &Facts, now: Timestamp) -> bool {
        let forked = facts.fork.is_none_or(|fork| fork && !self.forks);
        if forked {
            return false;
        }
        let left_out = self.not.as_ref().map(|not| not.judged(facts, now, true));
        self.asks.judged(facts, now, true) != Some(false) && left_out != Some(Some(true))
    }
}

#[cfg(test)]
mod tests;
