//! What a source naming one package or repository does while its
//! registry has no such package or repository yet (ADR-0122).

use herald_core::{Cursor, Duration, Polled};
use jiff::{SignedDuration, Timestamp};

use super::RegistryOptions;

/// What a source naming one package or repository does where its registry
/// answers that it has no such package or repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Unpublished {
    /// The poll fails, as it does on any answer that is not its versions.
    #[default]
    Fail,
    /// The poll finds nothing yet, for `unpublished_window` from the poll
    /// that first finds it missing, and announces its first versions once
    /// the registry has them.
    Wait,
}

/// How long a source waits for its first version where
/// `unpublished_window` is absent.
pub(crate) const UNPUBLISHED_WINDOW: SignedDuration = SignedDuration::from_hours(30 * 24);

/// The longest `unpublished_window`.
pub(crate) const UNPUBLISHED_WINDOW_MOST: SignedDuration = SignedDuration::from_hours(365 * 24);

/// What a source names one of, and why a source taking many waits for
/// none, as its refusals say.
pub(crate) type Named = (&'static str, &'static str);

/// How long a source waits for its first version, given `unpublished` and
/// `window`, where it waits for one.
pub(crate) fn waits(
    unpublished: Option<Unpublished>,
    window: Option<Duration>,
) -> Option<SignedDuration> {
    (unpublished.unwrap_or_default() == Unpublished::Wait)
        .then(|| window.map_or(UNPUBLISHED_WINDOW, |window| window.0))
}

/// Whether `unpublished` and `window` are given only where they mean
/// something: on a source that names `one`, the window
/// beside `unpublished = "wait"` and within [`UNPUBLISHED_WINDOW_MOST`].
pub(crate) fn unpublished_check(
    one: bool,
    (unpublished, window): (Option<Unpublished>, Option<Duration>),
    (noun, many): Named,
) -> Result<(), (&'static str, String)> {
    if !one && unpublished.is_some() {
        return Err((
            "unpublished",
            format!(
                "unpublished is what a source naming one {noun} does before it is published, and {many}, or remove unpublished"
            ),
        ));
    }
    let waited = waits(unpublished, window);
    if window.is_some() && waited.is_none() {
        return Err((
            "unpublished_window",
            format!(
                "unpublished_window is how long a source waits for its {noun}'s first version, which only unpublished = \"wait\" does; set it, or remove unpublished_window"
            ),
        ));
    }
    if waited.is_some_and(|window| window > UNPUBLISHED_WINDOW_MOST) {
        return Err((
            "unpublished_window",
            format!(
                "unpublished_window is at most \"{}\"; shorten it",
                Duration(UNPUBLISHED_WINDOW_MOST).written()
            ),
        ));
    }
    Ok(())
}

/// Whether `cursor` has seen no version, so what the registry has none of
/// is still to be published.
pub(crate) fn unseen(cursor: Option<&Cursor>) -> bool {
    cursor.is_none_or(|cursor| cursor.seen.is_empty())
}

/// What a poll at `now` finds of what its registry has none of yet:
/// nothing, marked with when a poll first found it missing, until `window`
/// from then has passed; past it, when that was.
pub(crate) fn waiting(
    window: SignedDuration,
    cursor: Option<&Cursor>,
    now: Timestamp,
) -> Result<Polled, Timestamp> {
    let since = cursor.and_then(|cursor| cursor.unpublished).unwrap_or(now);
    if now.duration_since(since) > window {
        return Err(since);
    }
    Ok(Polled {
        unpublished: Some(since),
        ..Polled::default()
    })
}

/// What a registry source names one of.
const PACKAGE: Named = (
    "package",
    "a namespace lists only published packages; give package",
);

impl RegistryOptions {
    /// How long the source waits for its package's first version, where it
    /// waits for one.
    #[must_use]
    pub fn waits(&self) -> Option<SignedDuration> {
        waits(self.unpublished, self.unpublished_window)
    }

    /// Whether `unpublished` and `unpublished_window` are given only where
    /// they mean something: on a source naming one package.
    pub(super) fn unpublished_check(&self) -> Result<(), String> {
        unpublished_check(
            self.package.is_some(),
            (self.unpublished, self.unpublished_window),
            PACKAGE,
        )
        .map_err(|(_, why)| why)
    }
}

#[cfg(test)]
mod tests;
