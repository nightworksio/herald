//! Why a poll found nothing to read.

use std::fmt;

use herald_core::status::{lasting, succeeded};
use herald_wire::SourceError;
use herald_wire::oci::Failure;

/// Why a poll found nothing to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unpolled {
    /// The source could not be reached.
    Unreachable(String),
    /// Its answer could not be read.
    Unreadable(String),
    /// Its forge answered the read with a status that is no success, as
    /// the reason says: one of the 400s but 408 and 429 fails the run at
    /// once, as a later poll is answered the same (ADR-0125).
    Answered {
        /// The status.
        status: u16,
        /// What it said, in plain words.
        reason: String,
    },
    /// Its forge answered that the rate limit on its token or address was
    /// reached, as the reason says, with when it resets where the forge
    /// said: never a refusal, so nothing folds in its place.
    RateLimited(String),
    /// What its source names was answered as not found, as the reason
    /// says, where the source waits for it (`missing = "wait"`, ADR-0129):
    /// nothing yet, and never a failed poll.
    Missing(String),
}

impl Unpolled {
    /// The source could not be reached, as `error` says.
    pub fn unreachable(error: impl fmt::Display) -> Self {
        Self::Unreachable(error.to_string())
    }

    /// Its answer could not be read, as `error` says.
    pub fn unreadable(error: impl fmt::Display) -> Self {
        Self::Unreadable(error.to_string())
    }

    /// Its forge's answer of `status` could not be read, as `error` says:
    /// one that is no success carries its status.
    pub fn answered(status: u16, error: impl fmt::Display) -> Self {
        if succeeded(status) {
            Self::unreadable(error)
        } else {
            Self::Answered {
                status,
                reason: error.to_string(),
            }
        }
    }

    /// The status its forge refused the read with, where a later poll is
    /// refused the same: one of the 400s but 408 and 429 (ADR-0125).
    #[must_use]
    pub const fn refused(&self) -> Option<u16> {
        match self {
            Self::Answered { status, .. } if lasting(*status) => Some(*status),
            _ => None,
        }
    }

    /// Why the source was not read, in plain words.
    #[must_use]
    pub fn into_reason(self) -> String {
        match self {
            Self::Unreachable(said)
            | Self::Unreadable(said)
            | Self::Answered { reason: said, .. }
            | Self::RateLimited(said)
            | Self::Missing(said) => said,
        }
    }
}

impl From<SourceError> for Unpolled {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::RateLimited { reason } => Self::RateLimited(reason),
            SourceError::Answered { status, .. } => Self::answered(status, error),
            error => Self::unreadable(error),
        }
    }
}

impl From<Failure> for Unpolled {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure {
                unreachable: true,
                why,
                ..
            } => Self::Unreachable(why),
            Failure {
                status: Some(status),
                why,
                ..
            } => Self::answered(status, why),
            Failure { why, .. } => Self::Unreadable(why),
        }
    }
}
