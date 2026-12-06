//! What `herald status` says of how each source stood after its last poll:
//! how many of its polls in a row failed, whether that fails its runs, and
//! the status its forge refused the last with where that fails them at
//! once (ADR-0125), and whether its last poll stopped at the most pages
//! one poll reads (ADR-0128).

use std::collections::BTreeMap;

use herald_core::{Standings, Stood};
use serde::Serialize;

/// How the sources asked for stood after their last polls, and how many
/// failed polls in a row fail a run.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Sources {
    /// Each source whose last poll failed or stopped at the most pages one
    /// poll reads, by its name, and how it stood.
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
                    !stood.clear() && source.is_none_or(|source| source == name)
                })
                .collect(),
            failing_polls,
        }
    }

    /// Whether a source's polls failed as many times in a row as fail a
    /// run, or its forge refused the last as it refuses every later one.
    pub(crate) fn failing(&self) -> bool {
        self.sources
            .values()
            .any(|stood| stood.refused.is_some() || stood.failed >= self.failing_polls)
    }

    /// A line for each source whose polls failed, saying how many in a
    /// row, since when, and whether that fails its runs, naming the status
    /// its forge refused the last with where that fails them at once, and
    /// one for each
    /// whose last poll stopped at the most pages one poll reads.
    pub(crate) fn lines(&self) -> Vec<String> {
        self.sources
            .iter()
            .flat_map(|(name, stood)| [self.failed(name, stood), cut(name, stood)])
            .flatten()
            .collect()
    }

    /// The line of `name`, which stood as `stood`, where its last poll
    /// failed.
    fn failed(&self, name: &str, stood: &Stood) -> Option<String> {
        (stood.failed > 0).then(|| {
            let since = stood
                .since
                .map(|since| format!(", the first at {since}"))
                .unwrap_or_default();
            let fails = if let Some(status) = stood.refused {
                format!("its forge refused the last with {status}, as it refuses each later poll until the config or its token changes, so its runs fail at once")
            } else if stood.failed >= self.failing_polls {
                "as many as [run] failing_polls lets, so its runs fail".to_owned()
            } else {
                format!("its runs fail once {} do", self.failing_polls)
            };
            format!(
                "sources.{name}: {} of its polls in a row failed{since}; {fails}.",
                stood.failed
            )
        })
    }
}

/// The line of `name`, which stood as `stood`, where its last poll stopped
/// at the most pages one poll reads before it reached what the poll before
/// had read (ADR-0128).
fn cut(name: &str, stood: &Stood) -> Option<String> {
    stood.cut.map(|cut| {
        format!(
            "sources.{name}: its last poll, at {cut}, stopped at the most pages one poll reads before it reached what the poll before had read; raise sources.{name}.pages, or poll it more often."
        )
    })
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
            refused: None,
            cut: None,
        };
        Standings {
            sources: BTreeMap::from([
                ("gate".to_owned(), failed(1)),
                (
                    "gone".to_owned(),
                    Stood {
                        refused: Some(404),
                        ..failed(1)
                    },
                ),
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
    fn each_failing_or_cut_source_says_how_its_last_polls_went_and_whether_its_runs_fail() {
        let sources = Sources::of(standings(), None, 3);
        assert_eq!(
            sources.lines(),
            [
                "sources.gate: 1 of its polls in a row failed, the first at 2025-12-06T05:46:40Z; its runs fail once 3 do.",
                "sources.gone: 1 of its polls in a row failed, the first at 2025-12-06T05:46:40Z; its forge refused the last with 404, as it refuses each later poll until the config or its token changes, so its runs fail at once.",
                "sources.runs: 3 of its polls in a row failed, the first at 2025-12-06T05:46:40Z; as many as [run] failing_polls lets, so its runs fail.",
                "sources.tags: its last poll, at 2025-12-06T05:46:40Z, stopped at the most pages one poll reads before it reached what the poll before had read; raise sources.tags.pages, or poll it more often.",
            ]
        );
        assert!(sources.failing());
        assert!(!Sources::of(standings(), Some("runs"), 4).failing());
        assert!(
            Sources::of(standings(), Some("gone"), 4).failing(),
            "a refusal that lasts fails its runs however few polls failed"
        );
    }

    #[test]
    fn a_source_asked_for_is_the_only_one_shown() {
        let gate = Sources::of(standings(), Some("gate"), 3);
        assert_eq!(gate.sources.keys().collect::<Vec<_>>(), ["gate"]);
        assert!(!gate.failing());
        let tags = Sources::of(standings(), Some("tags"), 1);
        assert_eq!(tags.sources.keys().collect::<Vec<_>>(), ["tags"]);
        assert!(!tags.failing(), "a cut poll does not fail a run");
        assert!(
            Sources::of(standings(), Some("other"), 3)
                .sources
                .is_empty()
        );
        assert_eq!(
            serde_json::to_value(Sources::of(standings(), Some("gone"), 3)).unwrap()["sources"],
            serde_json::json!({"gone": {"failed": 1, "since": "2025-12-06T05:46:40Z", "refused": 404}})
        );
        assert_eq!(
            serde_json::to_value(&gate).unwrap(),
            serde_json::json!({
                "sources": {"gate": {"failed": 1, "since": "2025-12-06T05:46:40Z"}},
                "failing_polls": 3,
            })
        );
    }
}
