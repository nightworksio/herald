//! A branch has one pull request in flight: a step leases the branch after
//! its gesture's record says it is being called and before the call, and
//! releases it once settled, so a run that finds another pull request's
//! lease of the branch unended takes no step of its own, and one that
//! finds it ended takes it over.

use herald_core::merging::{FLIGHT_LEASE, Flight, FlightKey, GestureKey, StepKind, Stepped};
use herald_flows::{Acted, FLOWN, Next, UNCLAIMED};
use herald_ports::Actions as _;
use jiff::SignedDuration;

use super::{
    Failing, Fault, GITHUB_API, MERGE, applied, github, healthy, kept_step, key, left, steps, taken,
};
use crate::harness::NOON;
use crate::merging::handed::{BASE, HEAD, NEW_HEAD};

/// The branch `main` of `o/r` on GitHub.
fn branch() -> FlightKey {
    FlightKey {
        api: GITHUB_API.to_owned(),
        repository: "o/r".to_owned(),
        branch: "main".to_owned(),
    }
}

/// The gesture queuing pull request 8.
fn other() -> GestureKey {
    GestureKey {
        number: 8,
        gesture: 502,
        ..key()
    }
}

/// `store` holding the branch for pull request 8's step, its lease taken
/// `ago`.
fn flying(store: &Failing, ago: SignedDuration) -> Flight {
    let flight = Flight::leased(branch(), other(), NOON.checked_sub(ago).unwrap());
    pollster::block_on(store.inner.put_flight(&flight, None)).unwrap();
    flight
}

/// The branch's record in `store`.
fn kept(store: &Failing) -> Flight {
    pollster::block_on(store.inner.flight(&branch()))
        .unwrap()
        .unwrap()
        .value
}

#[test]
fn another_pull_request_s_unended_lease_on_the_branch_keeps_the_next_from_its_step() {
    let store = healthy();
    let held = flying(&store, SignedDuration::from_mins(1));
    let forge = github(HEAD, &[], 0);
    assert_eq!(
        applied("", (&store, &forge), true),
        [Next::Acted(Acted::Unsent(
            StepKind::Merge,
            FLOWN.to_owned()
        ))]
    );
    assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
    assert_eq!(steps(&store)[0].4, Stepped::Unsent);
    assert_eq!(kept(&store), held);
}

#[test]
fn a_lease_ended_or_released_is_taken_over_and_the_step_releases_its_own_once_settled() {
    let released = |store: &Failing| {
        let flight = flying(store, SignedDuration::from_mins(1));
        let at = pollster::block_on(store.inner.flight(&branch()))
            .unwrap()
            .unwrap()
            .version;
        pollster::block_on(store.inner.put_flight(&flight.released(NOON), Some(at))).unwrap();
    };
    let ended = |store: &Failing| {
        flying(store, FLIGHT_LEASE);
    };
    for holding in [released as fn(&Failing), ended] {
        let store = healthy();
        holding(&store);
        let forge = github(HEAD, &[], 0);
        assert_eq!(
            applied("", (&store, &forge), true),
            [Next::Acted(Acted::Stepped(StepKind::Merge, Stepped::Took))]
        );
        assert_eq!(forge.carrying("write-value"), [MERGE]);
        let own = kept(&store);
        assert_eq!((own.gesture, own.until), (key(), NOON));
    }
}

#[test]
fn a_branch_whose_record_could_not_be_read_or_another_run_wrote_first_takes_no_step() {
    for fault in [Fault::ReadsFlight, Fault::FlightConflicts] {
        let store = Failing { fault, ..healthy() };
        let forge = github(HEAD, &[], 0);
        assert_eq!(
            applied("", (&store, &forge), true),
            [Next::Acted(Acted::Unsent(
                StepKind::Merge,
                UNCLAIMED.to_owned()
            ))]
        );
        assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
    }
}

#[test]
fn a_head_moved_while_its_own_update_s_end_is_unknown_holds_the_pull_request_in_the_queue() {
    let store = healthy();
    let step = taken(StepKind::Update, (HEAD, BASE), true, Stepped::Calling);
    kept_step(&store, step.clone());
    let forge = github(NEW_HEAD, &[HEAD], 0);
    assert_eq!(applied("", (&store, &forge), true), [Next::Held(step)]);
    assert_eq!(left(&store), None);
}
