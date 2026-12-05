//! The versions a route takes: a glob or a regular expression the whole
//! version matches, less what its `not` matches, chosen as
//! [`crate::Chosen`] chooses (ADR-0003).

use regex::{Regex, RegexBuilder};

use crate::{Pattern, Size};

/// The most bytes a route's version expression compiles to.
pub const MOST_VERSIONS_COMPILED: usize = 64 * Size::KIB;

/// A way of naming versions: a glob in which `*` stands for any run of
/// characters and `?` for any one, or a regular expression, each matching
/// the whole version.
#[derive(Debug, Clone)]
pub enum VersionPattern {
    /// A glob.
    Glob(Pattern),
    /// A regular expression, as written and as compiled to match the whole
    /// version.
    Regex(String, Regex),
}

impl VersionPattern {
    /// The regular expression `expression`, matching the whole version.
    ///
    /// # Errors
    ///
    /// Why it is no regular expression herald reads, or compiles to more
    /// than [`MOST_VERSIONS_COMPILED`] bytes.
    pub fn regex(expression: &str) -> Result<Self, String> {
        RegexBuilder::new(&format!("^(?:{expression})$"))
            .size_limit(MOST_VERSIONS_COMPILED)
            .build()
            .map(|compiled| Self::Regex(expression.to_owned(), compiled))
            .map_err(|error| match error {
                regex::Error::CompiledTooBig(_) => {
                    format!("it compiles to more than {MOST_VERSIONS_COMPILED} bytes")
                }
                other => format!(
                    "it is no regular expression herald reads: {}",
                    other
                        .to_string()
                        .lines()
                        .find_map(|line| line.strip_prefix("error: "))
                        .unwrap_or("it does not compile")
                ),
            })
    }

    /// Whether `version` matches it whole.
    #[must_use]
    pub fn matches(&self, version: &str) -> bool {
        match self {
            Self::Glob(glob) => glob.matches(version),
            Self::Regex(_, compiled) => compiled.is_match(version),
        }
    }
}

impl PartialEq for VersionPattern {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Glob(mine), Self::Glob(theirs)) => mine == theirs,
            (Self::Regex(mine, _), Self::Regex(theirs, _)) => mine == theirs,
            _ => false,
        }
    }
}

impl Eq for VersionPattern {}

impl crate::Matches for VersionPattern {
    fn matches(&self, version: &str) -> bool {
        Self::matches(self, version)
    }
}

/// The versions a route takes: those its `taken` pattern matches, every
/// one where it has none, but none its `not` pattern matches.
pub type Versions = crate::Chosen<VersionPattern>;

impl Versions {
    /// The versions the glob `glob` matches.
    #[must_use]
    pub fn glob(glob: impl Into<String>) -> Self {
        Self {
            taken: vec![VersionPattern::Glob(Pattern::new(glob))],
            not: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
