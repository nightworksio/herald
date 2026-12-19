use herald_core::{SourceName, Standings, Stood};
use herald_flows::{Ports, Stop, Sweep, Swept, stood};
use herald_ports::Cursors as _;
use herald_testing::{FakeClock, FakeSigner};

use crate::harness::*;

fn swept(source: &str, outcome: Sweep) -> Swept {
    Swept {
        source: SourceName::new(source),
        member: None,
        outcome,
    }
}

fn stopped() -> Sweep {
    Sweep::Stopped(Stop::Source("GitHub answered 502".to_owned()))
}

fn round(store: &Failing, sweeps: Vec<Swept>) -> Vec<Sweep> {
    let config = config("");
    let clock = FakeClock::at(NOON);
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store,
        clock: &clock,
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    pollster::block_on(stood(&config, &ports, sweeps))
        .into_iter()
        .map(|swept| swept.outcome)
        .collect()
}

fn failed(polls: Result<u32, String>) -> Sweep {
    Sweep::Failed {
        sweep: Box::new(stopped()),
        polls,
        most: 3,
    }
}

fn standings(store: &Failing) -> Standings {
    pollster::block_on(store.inner.standings())
        .unwrap()
        .map(|read| read.value)
        .unwrap_or_default()
}

#[test]
fn a_failed_poll_is_told_with_how_many_of_its_source_s_polls_in_a_row_failed() {
    let store = healthy();
    for polls in 1..=3 {
        assert_eq!(
            round(
                &store,
                vec![swept("gate", stopped()), swept("tags", Sweep::Unchanged)]
            ),
            [failed(Ok(polls)), Sweep::Unchanged]
        );
    }
    assert_eq!(
        standings(&store).of("gate"),
        Stood {
            failed: 3,
            since: Some(NOON),
            refused: None,
            cut: None,
        }
    );
    assert_eq!(
        standings(&store).sources.len(),
        1,
        "a sound source is not named"
    );
}

#[test]
fn a_sound_poll_clears_its_source_and_a_source_not_polled_stands_as_it_did() {
    let store = healthy();
    round(
        &store,
        vec![swept("gate", stopped()), swept("tags", stopped())],
    );
    assert_eq!(
        round(&store, vec![swept("gate", Sweep::Unchanged)]),
        [Sweep::Unchanged]
    );
    let kept = standings(&store);
    assert_eq!(kept.of("gate"), Stood::default());
    assert_eq!(kept.of("tags").failed, 1);
    assert_eq!(
        round(&store, vec![swept("tags", stopped())]),
        [failed(Ok(2))]
    );
}

#[test]
fn a_member_that_fails_fails_its_owner_s_poll_once_however_many_members_failed() {
    let store = healthy();
    let member = |outcome| Swept {
        member: Some("o/a".to_owned()),
        ..swept("owner", outcome)
    };
    assert_eq!(
        round(
            &store,
            vec![
                member(stopped()),
                member(stopped()),
                member(Sweep::Unchanged)
            ]
        ),
        [failed(Ok(1)), failed(Ok(1)), Sweep::Unchanged]
    );
}

#[test]
fn a_round_with_no_failure_writes_nothing_where_every_source_was_sound() {
    let store = Failing {
        fault: Fault::StandingsConflicts,
        ..healthy()
    };
    assert_eq!(
        round(&store, vec![swept("gate", Sweep::Unchanged)]),
        [Sweep::Unchanged]
    );
    assert_eq!(*store.writes.lock().unwrap(), 0);
}

#[test]
fn a_failed_poll_fails_the_run_where_how_its_source_stood_cannot_be_kept() {
    let unread = Failing {
        fault: Fault::ReadsStandings,
        ..healthy()
    };
    assert_eq!(
        round(&unread, vec![swept("gate", stopped())]),
        [failed(Err(
            "the store could not be reached: broken".to_owned()
        ))]
    );
    let raced = Failing {
        fault: Fault::StandingsConflicts,
        ..healthy()
    };
    let outcome = round(&raced, vec![swept("gate", stopped())]);
    assert_eq!(
        outcome,
        [failed(Err(
            "other runs kept how their sources stood first each time it was written".to_owned()
        ))]
    );
    assert!(outcome[0].fails_the_run());
    assert_eq!(
        *raced.writes.lock().unwrap(),
        3,
        "as many as [store] attempts"
    );
}

#[test]
fn a_source_the_run_s_limit_stopped_before_it_was_read_stands_as_it_did() {
    let store = healthy();
    round(&store, vec![swept("gate", stopped())]);
    let limited = Sweep::Stopped(Stop::Limit("the poll reached its deadline".to_owned()));
    assert_eq!(
        round(&store, vec![swept("gate", limited.clone())]),
        [limited]
    );
    assert_eq!(standings(&store).of("gate").failed, 1);
    assert_eq!(
        round(&store, vec![swept("gate", stopped())]),
        [failed(Ok(2))]
    );
}

fn polled(cut: bool) -> Sweep {
    Sweep::Polled {
        first: false,
        begun: std::collections::BTreeSet::new(),
        cut,
        found: 3,
        announced: Vec::new(),
        cursor: herald_flows::Remembered::Advanced,
        remembers: 3,
    }
}

#[test]
fn a_poll_cut_at_its_most_pages_is_kept_and_a_poll_that_reached_clears_it() {
    let store = healthy();
    assert_eq!(
        round(&store, vec![swept("gate", polled(true))]),
        [polled(true)],
        "a cut poll is not a failed one"
    );
    assert_eq!(
        standings(&store).of("gate"),
        Stood {
            failed: 0,
            since: None,
            refused: None,
            cut: Some(NOON),
        }
    );
    round(&store, vec![swept("gate", polled(false))]);
    assert_eq!(standings(&store).of("gate"), Stood::default());
}

#[test]
fn a_poll_waiting_for_what_its_source_names_is_no_failure_and_clears_its_source() {
    let store = healthy();
    round(&store, vec![swept("mirror", stopped())]);
    let missing = || Sweep::Missing("GitLab's project was not found".to_owned());
    assert!(!missing().failed());
    assert_eq!(round(&store, vec![swept("mirror", missing())]), [missing()]);
    assert_eq!(standings(&store).of("mirror"), Stood::default());
}

#[test]
fn a_report_whose_cursor_could_not_be_written_is_a_failed_poll() {
    let reported = |cursor| Sweep::Reported {
        window: herald_core::Identity::new("report/weekly/2027-01-15"),
        pulls: 2,
        shown: 1,
        announced: Vec::new(),
        cursor,
    };
    let unwritten = herald_flows::Remembered::Failed(Stop::Store("broken".to_owned()));
    assert!(reported(unwritten).failed());
    assert!(!reported(herald_flows::Remembered::Advanced).failed());
}

#[test]
fn a_failed_sweep_fails_the_run_once_as_many_polls_in_a_row_failed_as_may() {
    let failing = |polls: Result<u32, String>| Sweep::Failed {
        sweep: Box::new(stopped()),
        polls,
        most: 3,
    };
    assert!(!failing(Ok(2)).fails_the_run());
    assert!(failing(Ok(3)).fails_the_run());
    assert!(failing(Ok(4)).fails_the_run());
    assert!(failing(Err("unknown".to_owned())).fails_the_run());
    assert!(stopped().fails_the_run());
    assert!(!Sweep::Unchanged.fails_the_run());
}

#[test]
fn a_poll_its_forge_refused_for_good_fails_the_run_at_the_first_failure() {
    let denied = Sweep::Stopped(Stop::Denied(404, "GitHub answered 404".to_owned()));
    assert_eq!(denied.refused(), Some(404));
    assert_eq!(
        (stopped().refused(), Sweep::Unchanged.refused()),
        (None, None)
    );
    let store = healthy();
    let outcome = round(&store, vec![swept("gate", denied.clone())]);
    assert_eq!(
        outcome,
        [Sweep::Failed {
            sweep: Box::new(denied),
            polls: Ok(1),
            most: 3,
        }]
    );
    assert!(outcome[0].fails_the_run());
    assert!(!failed(Ok(1)).fails_the_run());
    assert_eq!(standings(&store).of("gate").refused, Some(404));
    round(&store, vec![swept("gate", stopped())]);
    assert_eq!(
        (
            standings(&store).of("gate").failed,
            standings(&store).of("gate").refused
        ),
        (2, None),
        "a failure that may pass names no refusal"
    );
}
