//! Names chosen by what they match, less what their `not` matches: a
//! route's versions and a source's runs by workflow (ADR-0003, ADR-0050).

use crate::Glob;

/// What a name is matched against.
pub trait Matches {
    /// Whether `name` matches it.
    fn matches(&self, name: &str) -> bool;
}

impl Matches for Glob {
    fn matches(&self, name: &str) -> bool {
        Self::matches(self, name)
    }
}

/// The names those of `taken` match, every name where it is empty, less
/// those any of `not` matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen<P> {
    /// What a name matches, any of them, to be taken.
    pub taken: Vec<P>,
    /// What a name matches, any of them, to be left out, whatever `taken`
    /// says.
    pub not: Vec<P>,
}

impl<P> Default for Chosen<P> {
    fn default() -> Self {
        Self {
            taken: Vec::new(),
            not: Vec::new(),
        }
    }
}

impl<P: Matches> Chosen<P> {
    /// Whether it takes `name`.
    #[must_use]
    pub fn takes(&self, name: &str) -> bool {
        (self.taken.is_empty() || self.taken.iter().any(|taken| taken.matches(name)))
            && !self.not.iter().any(|not| not.matches(name))
    }
}

impl<P> Chosen<P> {
    /// Whether it takes every name.
    #[must_use]
    pub fn is_everything(&self) -> bool {
        self.taken.is_empty() && self.not.is_empty()
    }
}

#[cfg(test)]
mod tests;
