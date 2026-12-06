//! What doctor names of a source whose last poll stopped at the most pages
//! one poll reads (ADR-0128).

use herald_core::{Standings, Stood};
use herald_flows::cut_short;
use herald_ports::Cursors as _;

use crate::harness::*;

fn cut() -> Stood {
    Stood {
        cut: Some(NOON),
        ..Stood::default()
    }
}

#[test]
fn a_source_whose_last_poll_was_cut_is_noted_and_one_herald_toml_lacks_is_not() {
    let store = healthy();
    let standings = Standings {
        sources: [("gate", cut()), ("gone", cut())]
            .into_iter()
            .map(|(name, stood)| (name.to_owned(), stood))
            .collect(),
    };
    pollster::block_on(store.inner.put_standings(&standings, None)).unwrap();
    let findings = pollster::block_on(cut_short(&config(""), &store));
    assert_eq!(
        findings.notes,
        [
            "sources.gate: its last poll, at 2026-10-31T12:00:00Z, stopped at the most pages one poll reads before it reached what the poll before had read, so what it left unread is not announced; raise sources.gate.pages, or poll it more often."
        ]
    );
    assert_eq!(findings.gaps, []);
    assert_eq!(
        pollster::block_on(cut_short(&config(""), &healthy())).notes,
        Vec::<String>::new()
    );
}

#[test]
fn how_each_source_stood_unread_is_a_gap() {
    let store = Failing {
        fault: Fault::ReadsStandings,
        ..healthy()
    };
    let findings = pollster::block_on(cut_short(&config(""), &store));
    assert_eq!(findings.gaps.len(), 1);
    assert_eq!(findings.gaps[0].key, "store");
}

#[test]
fn a_store_that_keeps_no_cursors_has_nothing_to_note() {
    let findings = pollster::block_on(cut_short(&config(""), &herald_ports::Unkept));
    assert_eq!(findings.notes, Vec::<String>::new());
    assert_eq!(findings.gaps, []);
}
