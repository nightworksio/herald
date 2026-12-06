//! `[run]`: how many routes and sources a run goes through at once, how
//! many polls of a source in a row may fail before one fails the run, and
//! how long a poll takes work.

use std::num::{NonZeroU32, NonZeroUsize};

use jiff::SignedDuration;

/// How many routes and sources a run goes through at once, how many polls
/// of a source in a row may fail before one fails the run, and how long a
/// poll takes work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// How many routes an event is announced to at once.
    pub routes: NonZeroUsize,
    /// How many sources a poll reads at once.
    pub sources: NonZeroUsize,
    /// How many polls of a source in a row may fail, each a warning,
    /// before a failed poll of it fails the run (ADR-0125).
    pub failing_polls: NonZeroU32,
    /// How long after its start a poll takes sources, events and sends.
    pub deadline: SignedDuration,
}

impl Run {
    /// How many routes are announced to at once where the config says
    /// nothing.
    pub(crate) const ROUTES: NonZeroUsize = NonZeroUsize::new(4).unwrap();
    /// How many sources are read at once where the config says nothing.
    pub(crate) const SOURCES: NonZeroUsize = NonZeroUsize::new(4).unwrap();
    /// How many polls of a source in a row may fail where the config says
    /// nothing.
    pub const FAILING_POLLS: NonZeroU32 = NonZeroU32::new(3).unwrap();
    /// The most a config may let fail: four times the default.
    pub const FAILING_POLLS_MOST: NonZeroU32 = NonZeroU32::new(12).unwrap();
    /// How long a poll takes work where the config says nothing.
    pub(crate) const DEADLINE: SignedDuration = SignedDuration::from_mins(15);
}

impl Default for Run {
    fn default() -> Self {
        Self {
            routes: Self::ROUTES,
            sources: Self::SOURCES,
            failing_polls: Self::FAILING_POLLS,
            deadline: Self::DEADLINE,
        }
    }
}
