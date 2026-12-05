//! The record herald keeps of the pull request its own queue has in flight
//! on a branch: the gesture whose steps it takes, claimed with
//! compare-and-set before each step, so two runs never step two pull
//! requests of one branch at once (ADR-0087).

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use super::{GestureKey, GestureRecord};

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

/// The gesture whose pull request herald's own queue has in flight on a
/// branch, and when a step claimed it last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flight {
    /// The branch.
    pub key: FlightKey,
    /// The gesture in flight.
    pub gesture: GestureKey,
    /// When a step claimed it last.
    pub at: Timestamp,
}

impl Flight {
    /// Whether the gesture `record` keeps, in flight here, still holds the
    /// branch as of `now`: it has not left the queue, and a step of it
    /// whose end is not known was recorded less than the queue's `wait`
    /// ago. An older one is a step a stopped run left, which holds the
    /// branch no longer.
    #[must_use]
    pub fn holds(record: &GestureRecord, (now, wait): (Timestamp, SignedDuration)) -> bool {
        record.own.left.is_none()
            && record
                .own
                .steps
                .iter()
                .any(|step| step.outcome.unknown() && now.duration_since(step.at) < wait)
    }
}
