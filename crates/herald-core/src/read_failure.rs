//! Why a read of a source failed, as the layer that reads its answers
//! says, so a source kind's poll stops on it without naming that layer
//! (ADR-0125).

use std::fmt;

/// Why a read of a source failed: whether the source was reached at
/// all, the status it answered with, and whether that was its rate limit.
pub trait ReadFailure: fmt::Display {
    /// Whether the source was reached at all.
    fn reached(&self) -> bool {
        true
    }

    /// The status the source answered with, where it answered one.
    fn status(&self) -> Option<u16> {
        None
    }

    /// Whether the source said the rate limit on its credential or address
    /// was reached.
    fn rate_limited(&self) -> bool {
        false
    }
}
