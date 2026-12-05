//! What `herald status` says of how each source stood after its last poll:
//! how many of its polls in a row failed, and whether that fails its runs
//! (ADR-0125).

use std::collections::BTreeMap;

use herald_core::{Standings, Stood};
use serde::Serialize;

/// How the sources asked for stood after their last polls, and how many
/// failed polls in a row fail a run.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Sources {
    /// Each source whose last poll failed, by its name, and how it stood.
    pub(crate) sources: BTreeMap<String, Stood>,
    /// How many failed polls of a source in a row fail a run, as `[run]
    /// failing_polls` says.
    pub(crate) failing_polls: u32,
}

impl Sources {
    /// The sources of `standings` that `source` names, or every one where
    /// it names none, a run failing once `failing_polls` of a source's
    /// polls in a row failed.
    pub(crate) fn of(standings: Standings, source: Option<&str>, failing_polls: u32) -> Self {
        Self {
            sources: standings
                .sources
                .into_iter()
                .filter(|(name, stood)| {
                    stood.failed > 0 && source.is_none_or(|source| source == name)
                })
                .collect(),
            failing_polls,
        }
    }

    /// Whether a source's polls failed as many times in a row as fail a
    /// run.
    pub(crate) fn failing(&self) -> bool {
        self.sources
            .values()
            .any(|stood| stood.failed >= self.failing_polls)
    }

    /// A line for each source, saying how many of its polls in a row
    /// failed, since when, and whether that fails its runs.
    pub(crate) fn lines(&self) -> Vec<String> {
        self.sources
            .iter()
            .map(|(name, stood)| {
                let since = stood
                    .since
                    .map(|since| format!(", the first at {since}"))
                    .unwrap_or_default();
                let fails = if stood.failed >= self.failing_polls {
                    "as many as [run] failing_polls lets, so its runs fail".to_owned()
                } else {
                    format!("its runs fail once {} do", self.failing_polls)
                };
                format!(
                    "sources.{name}: {} of its polls in a row failed{since}; {fails}.",
                    stood.failed
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::*;

    const NOON: Timestamp = Timestamp::constant(1_765_000_000, 0);

    fn standings() -> Standings {
        let failed = |failed| Stood {
            failed,
            since: Some(NOON),
            cut: None,
        };
        Standings {
            sources: BTreeMap::from([
                ("gate".to_owned(), failed(1)),
                ("runs".to_owned(), failed(3)),
                (
                    "tags".to_owned(),
                    Stood {
                        cut: Some(NOON),
                        ..Stood::default()
                    },
                ),
            ]),
        }
    }

    #[test]
    fn each_failing_source_says_how_many_polls_in_a_row_failed_and_whether_its_runs_fail() {
        let sources = Sources::of(standings(), None, 3);
        assert_eq!(
            sources.lines(),
            [
                "sources.gate: 1 of its polls in a row failed, the first at 2025-12-06T05:46:40Z; its runs fail once 3 do.",
                "sources.runs: 3 of its polls in a row failed, the first at 2025-12-06T05:46:40Z; as many as [run] failing_polls lets, so its runs fail.",
            ]
        );
        assert!(sources.failing());
        assert!(!Sources::of(standings(), None, 4).failing());
    }

    #[test]
    fn a_source_asked_for_is_the_only_one_shown() {
        let gate = Sources::of(standings(), Some("gate"), 3);
        assert_eq!(gate.sources.keys().collect::<Vec<_>>(), ["gate"]);
        assert!(!gate.failing());
        assert!(Sources::of(standings(), Some("tags"), 3).sources.is_empty());
        assert_eq!(
            serde_json::to_value(&gate).unwrap(),
            serde_json::json!({
                "sources": {"gate": {"failed": 1, "since": "2025-12-06T05:46:40Z"}},
                "failing_polls": 3,
            })
        );
    }
}
