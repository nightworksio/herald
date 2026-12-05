//! The versions a route takes: a glob or a regular expression the whole
//! version matches, less what its `not` matches (ADR-0003).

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

/// The versions a route takes: those `taken` matches, every one where it
/// is absent, but none `not` matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versions {
    /// What a version matches to be taken.
    pub taken: Option<VersionPattern>,
    /// What a version matches to be left out, whatever `taken` says.
    pub not: Option<VersionPattern>,
}

impl Versions {
    /// The versions the glob `glob` matches.
    #[must_use]
    pub fn glob(glob: impl Into<String>) -> Self {
        Self {
            taken: Some(VersionPattern::Glob(Pattern::new(glob))),
            not: None,
        }
    }

    /// Whether it takes `version`.
    #[must_use]
    pub fn takes(&self, version: &str) -> bool {
        self.taken
            .as_ref()
            .is_none_or(|taken| taken.matches(version))
            && !self.not.as_ref().is_some_and(|not| not.matches(version))
    }
}

#[cfg(test)]
mod tests;
