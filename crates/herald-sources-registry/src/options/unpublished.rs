//! What a source naming one package does while its registry has no such
//! package yet (ADR-0122).

use herald_core::Duration;
use jiff::SignedDuration;

use super::RegistryOptions;

/// What a source naming one package does where its registry answers that
/// it has no such package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Unpublished {
    /// The poll fails, as it does on any answer that is not the package's
    /// versions.
    #[default]
    Fail,
    /// The poll finds nothing yet, for `unpublished_window` from the poll
    /// that first finds the package missing, and announces its first
    /// versions once the registry has them.
    Wait,
}

/// How long a source waits for its package's first version where
/// `unpublished_window` is absent.
pub(crate) const UNPUBLISHED_WINDOW: SignedDuration = SignedDuration::from_hours(30 * 24);

/// The longest `unpublished_window`.
pub(crate) const UNPUBLISHED_WINDOW_MOST: SignedDuration = SignedDuration::from_hours(365 * 24);

impl RegistryOptions {
    /// How long the source waits for its package's first version, where it
    /// waits for one.
    #[must_use]
    pub fn waits(&self) -> Option<SignedDuration> {
        (self.unpublished.unwrap_or_default() == Unpublished::Wait).then(|| {
            self.unpublished_window
                .map_or(UNPUBLISHED_WINDOW, |window| window.0)
        })
    }

    /// Whether `unpublished` and `unpublished_window` are given only where
    /// they mean something: on a source naming one package, the window
    /// beside `unpublished = "wait"` and within [`UNPUBLISHED_WINDOW_MOST`].
    pub(super) fn unpublished_check(&self) -> Result<(), String> {
        if self.package.is_none() && self.unpublished.is_some() {
            return Err(
                "unpublished is what a source naming one package does before it is published, and a namespace lists only published packages; give package, or remove unpublished"
                    .to_owned(),
            );
        }
        if self.unpublished_window.is_some() && self.waits().is_none() {
            return Err(
                "unpublished_window is how long a source waits for its package's first version, which only unpublished = \"wait\" does; set it, or remove unpublished_window"
                    .to_owned(),
            );
        }
        if self
            .waits()
            .is_some_and(|window| window > UNPUBLISHED_WINDOW_MOST)
        {
            return Err(format!(
                "unpublished_window is at most \"{}\"; shorten it",
                Duration(UNPUBLISHED_WINDOW_MOST).written()
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
