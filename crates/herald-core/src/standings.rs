//! How each source stood after the polls that read it: how many in a row
//! failed and since when, the status its forge refused the last with where
//! that refusal lasts, and when its last poll stopped at its ceiling
//! before reaching what it read the time before (ADR-0125).

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// How each source stood after its last poll, by the source's name; a
/// source whose last poll neither failed nor stopped short is not named.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Standings {
    /// Each source named, and how it stood.
    pub sources: BTreeMap<String, Stood>,
}

/// How one source stood after its last poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stood {
    /// How many of its polls in a row failed, the last among them; 0
    /// where its last poll did not fail.
    #[serde(default)]
    pub failed: u32,
    /// When the first of those polls failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Timestamp>,
    /// The status its forge refused its last poll with, where a later poll
    /// is refused the same until its config or token changes, so its runs
    /// fail at once (ADR-0125).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<u16>,
    /// When its last poll stopped at its ceiling before it reached the
    /// newest it had seen, where it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<Timestamp>,
}

/// How one poll of a source went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Went {
    /// Whether it failed.
    pub failed: bool,
    /// The status its forge refused it with, where a later poll is refused
    /// the same.
    pub refused: Option<u16>,
    /// Whether it stopped at its ceiling before it reached the newest it
    /// had seen.
    pub cut: bool,
}

impl Stood {
    /// How a source stands after a poll that went as `went` at `now`, where
    /// it stood as this before.
    #[must_use]
    pub fn after(self, went: Went, now: Timestamp) -> Self {
        Self {
            failed: if went.failed {
                self.failed.saturating_add(1)
            } else {
                0
            },
            since: went.failed.then(|| self.since.unwrap_or(now)),
            refused: went.refused.filter(|_| went.failed),
            cut: went.cut.then_some(now),
        }
    }

    /// Whether it names nothing a source's next poll or `herald status`
    /// needs: its last poll neither failed nor stopped short.
    #[must_use]
    pub const fn clear(&self) -> bool {
        self.failed == 0 && self.cut.is_none()
    }
}

impl Standings {
    /// How each source stands once each of `polled` went as it says at
    /// `now`; a source not polled stands as it did.
    #[must_use]
    pub fn after<'a>(
        &self,
        polled: impl IntoIterator<Item = (&'a str, Went)>,
        now: Timestamp,
    ) -> Self {
        let mut sources = self.sources.clone();
        for (source, went) in polled {
            let stood = sources
                .get(source)
                .copied()
                .unwrap_or_default()
                .after(went, now);
            if stood.clear() {
                sources.remove(source);
            } else {
                sources.insert(source.to_owned(), stood);
            }
        }
        Self { sources }
    }

    /// How `source` stands: clear where it is not named.
    #[must_use]
    pub fn of(&self, source: &str) -> Stood {
        self.sources.get(source).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: Timestamp = Timestamp::constant(1_765_000_000, 0);
    const LATER: Timestamp = Timestamp::constant(1_765_001_800, 0);

    const FAILED: Went = Went {
        failed: true,
        refused: None,
        cut: false,
    };
    const CUT: Went = Went {
        failed: false,
        refused: None,
        cut: true,
    };
    const FINE: Went = Went {
        failed: false,
        refused: None,
        cut: false,
    };

    #[test]
    fn failed_polls_in_a_row_are_counted_from_the_first_until_one_does_not_fail() {
        let once = Standings::default().after([("gate", FAILED)], NOON);
        assert_eq!(
            once.of("gate"),
            Stood {
                failed: 1,
                since: Some(NOON),
                refused: None,
                cut: None
            }
        );
        let twice = once.after([("gate", FAILED), ("feed", FINE)], LATER);
        assert_eq!(
            twice.of("gate"),
            Stood {
                failed: 2,
                since: Some(NOON),
                refused: None,
                cut: None
            }
        );
        assert!(!twice.sources.contains_key("feed"));
        let healed = twice.after([("gate", FINE)], LATER);
        assert_eq!(healed, Standings::default());
        assert!(healed.of("gate").clear());
    }

    #[test]
    fn a_source_not_polled_stands_as_it_did_and_a_cut_names_the_last_poll_alone() {
        let cut = Standings::default().after([("runs", CUT), ("gate", FAILED)], NOON);
        assert_eq!(cut.of("runs").cut, Some(NOON));
        assert_eq!(cut.of("runs").failed, 0);
        let report = cut.after([("awaiting", FINE)], LATER);
        assert_eq!(report.of("gate").failed, 1);
        assert_eq!(report.of("runs").cut, Some(NOON));
        let read_whole = report.after([("runs", FINE)], LATER);
        assert!(!read_whole.sources.contains_key("runs"));
    }

    #[test]
    fn a_count_at_its_most_stays_there() {
        let most = Stood {
            failed: u32::MAX,
            since: Some(NOON),
            refused: None,
            cut: None,
        };
        assert_eq!(most.after(FAILED, LATER).failed, u32::MAX);
        assert_eq!(most.after(FAILED, LATER).since, Some(NOON));
    }

    #[test]
    fn a_refusal_that_lasts_names_its_status_until_a_poll_is_not_so_refused() {
        let refused = |status| Went {
            failed: true,
            refused: Some(status),
            cut: false,
        };
        let once = Standings::default().after([("gate", refused(404))], NOON);
        assert_eq!(
            once.of("gate"),
            Stood {
                failed: 1,
                since: Some(NOON),
                refused: Some(404),
                cut: None
            }
        );
        let again = once.after([("gate", refused(401))], LATER);
        assert_eq!(
            (again.of("gate").failed, again.of("gate").refused),
            (2, Some(401))
        );
        let passing = again.after([("gate", FAILED)], LATER);
        assert_eq!(
            (passing.of("gate").failed, passing.of("gate").refused),
            (3, None)
        );
        let unfailed = Stood::default().after(
            Went {
                failed: false,
                ..refused(404)
            },
            NOON,
        );
        assert_eq!(unfailed, Stood::default(), "only a failed poll is refused");
        assert!(unfailed.clear());
    }
}
