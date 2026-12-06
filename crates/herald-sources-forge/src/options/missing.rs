//! What a poll makes of the repository a source names answered as not
//! found (ADR-0129).

use herald_core::Missing;

use super::SourceOptions;

/// Why an owner source takes no `missing`.
const OWNED_MISSING: &str = "missing chooses what a poll makes of a repository source's repository answered as not found, and an owner source polls the repositories its owner lists; remove missing";

impl SourceOptions {
    /// What a poll makes of the repository it names answered as not found.
    #[must_use]
    pub fn missing(&self) -> Missing {
        self.missing.unwrap_or_default()
    }

    /// Whether `missing` is given only where the source names a repository.
    pub(super) fn missing_check(&self) -> Result<(), String> {
        match (&self.missing, &self.owner) {
            (Some(_), Some(_)) => Err(OWNED_MISSING.to_owned()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
