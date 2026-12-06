//! The record herald keeps of the pull request its own queue has in flight
//! on a branch: the gesture whose steps it takes, claimed with
//! compare-and-set before each step, so two runs never step two pull
//! requests of one branch at once (ADR-0087).

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use super::GestureKey;

/// The branch a flight is kept for: the base URL of the forge's API, the
/// repository's full path and the base branch's name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FlightKey {
    /// The base URL of the forge's API.
    pub api: String,
    /// The repository's full path.
    pub repository: String,
    /// The base branch.
    pub branch: String,
}

impl fmt::Display for FlightKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.api, self.repository, self.branch)
    }
}

/// How long a step's claim of its branch holds without being renewed:
/// shorter than the five minutes between the rounds the shipped schedules
/// run, so the round after a run that stopped mid-step finds the branch
/// free, and four times [`FLIGHT_RENEWED`], so three renewals may fail to
/// land, each bounded by `[http] total`'s 30 seconds, before it lapses.
pub const FLIGHT_LEASE: SignedDuration = SignedDuration::from_mins(2);

/// How often a step renews its claim of its branch while it works.
pub const FLIGHT_RENEWED: SignedDuration = SignedDuration::from_secs(30);

/// The gesture whose pull request herald's own queue has in flight on a
/// branch, and until when its step's lease holds the branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flight {
    /// The branch.
    pub key: FlightKey,
    /// The gesture in flight.
    pub gesture: GestureKey,
    /// When a step claimed it.
    pub at: Timestamp,
    /// When the lease ends, unless the step renews it first; a step that
    /// ended released it, its lease ending then.
    pub until: Timestamp,
}

impl Flight {
    /// The lease of `gesture`'s step on the branch `key`, from `now`.
    #[must_use]
    pub fn leased(key: FlightKey, gesture: GestureKey, now: Timestamp) -> Self {
        Self {
            key,
            gesture,
            at: now,
            until: now.checked_add(FLIGHT_LEASE).unwrap_or(Timestamp::MAX),
        }
    }

    /// It renewed as of `now`.
    #[must_use]
    pub fn renewed(self, now: Timestamp) -> Self {
        Self {
            until: now.checked_add(FLIGHT_LEASE).unwrap_or(Timestamp::MAX),
            ..self
        }
    }

    /// It released as of `now`.
    #[must_use]
    pub fn released(self, now: Timestamp) -> Self {
        Self { until: now, ..self }
    }

    /// Whether it keeps `gesture`'s step from the branch as of `now`: a
    /// lease of another gesture's step that has not ended.
    #[must_use]
    pub fn holds(&self, gesture: &GestureKey, now: Timestamp) -> bool {
        self.gesture != *gesture && now < self.until
    }
}
