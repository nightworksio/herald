use jiff::SignedDuration;

use crate::ActivityBounds;

/// How long a store keeps what herald records before housekeeping forgets
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// How long a webhook delivery's id is kept after it was admitted
    /// (ADR-0013).
    pub deliveries: SignedDuration,
    /// How long a ledger entry, and its deliveries to followers' inboxes,
    /// are kept after a run last claimed it or marked it found again; for
    /// ever where `None` (ADR-0005, ADR-0128).
    pub ledger: Option<SignedDuration>,
    /// How long a Note is kept after it was published; for ever where
    /// `None`.
    pub notes: Option<SignedDuration>,
    /// How long what a model answered a task is kept after it answered;
    /// for ever where `None` (ADR-0057).
    pub decisions: Option<SignedDuration>,
    /// How long a pull request is kept after it closed; for ever where
    /// `None` (ADR-0061).
    pub pulls: Option<SignedDuration>,
    /// How much of what herald did is kept, where it is kept at all
    /// (ADR-0099).
    pub activity: Option<ActivityBounds>,
}

impl Retention {
    /// How long a delivery's id is kept by default: a week.
    pub const DELIVERIES: SignedDuration = SignedDuration::from_hours(7 * 24);
    /// How long a ledger entry is kept by default: 90 days.
    pub const LEDGER: SignedDuration = SignedDuration::from_hours(90 * 24);
    /// How long a decision is kept by default: 30 days.
    pub const DECISIONS: SignedDuration = SignedDuration::from_hours(30 * 24);
    /// How long a closed pull request is kept by default: 30 days.
    pub const PULLS: SignedDuration = SignedDuration::from_hours(30 * 24);
    /// The shortest a delivery's id may be kept: longer than any sender
    /// herald admits from goes on retrying one. Mastodon's sixteen retries
    /// span about two days.
    pub const LONGEST_RETRY: SignedDuration = SignedDuration::from_hours(3 * 24);
}

impl Default for Retention {
    fn default() -> Self {
        Self {
            deliveries: Self::DELIVERIES,
            ledger: Some(Self::LEDGER),
            notes: None,
            decisions: Some(Self::DECISIONS),
            pulls: Some(Self::PULLS),
            activity: Some(ActivityBounds::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;

    #[test]
    fn deliveries_are_kept_a_week_entries_90_days_and_notes_for_ever() {
        assert_eq!(Retention::DELIVERIES.as_secs(), 7 * DAY);
        assert_eq!(Retention::LEDGER.as_secs(), 90 * DAY);
        assert_eq!(Retention::LONGEST_RETRY.as_secs(), 3 * DAY);
        assert_eq!(Retention::DECISIONS.as_secs(), 30 * DAY);
        assert_eq!(Retention::PULLS.as_secs(), 30 * DAY);
        assert_eq!(
            Retention::default(),
            Retention {
                deliveries: Retention::DELIVERIES,
                ledger: Some(Retention::LEDGER),
                notes: None,
                decisions: Some(Retention::DECISIONS),
                pulls: Some(Retention::PULLS),
                activity: Some(ActivityBounds {
                    most: 2000,
                    kept: SignedDuration::from_hours(14 * 24),
                    refusals_every: SignedDuration::from_mins(1),
                }),
            }
        );
    }
}
