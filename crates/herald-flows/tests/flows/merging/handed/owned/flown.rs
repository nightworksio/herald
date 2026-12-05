//! A branch has one pull request in flight: a step claims the branch after
//! its gesture's record says it is being called and before the call, so a
//! run that finds another pull request's step of unknown end there takes
//! no step of its own.

use herald_core::merging::{
    Flight, FlightKey, GestureKey, GestureRecord, Leaving, Left, Own, StepKind, Stepped,
};
use herald_flows::{Acted, FLOWN, Next, UNCLAIMED};
use herald_ports::Actions as _;
use jiff::SignedDuration;

use super::{
    Failing, Fault, GITHUB_API, MERGE, applied, gestured_at, github, healthy, kept_step, key, left,
    steps, taken,
};
use crate::harness::NOON;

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

/// `store` holding the branch for pull request 8, whose merge called `ago`
/// came to `outcome`, and which left the queue where `left` says.
fn flying(store: &Failing, (ago, outcome): (SignedDuration, Stepped), left: Option<Left>) {
    let mut step = taken(StepKind::Merge, ("h9", "b1"), true, outcome);
    step.at = NOON.checked_sub(ago).unwrap();
    let record = GestureRecord {
        key: other(),
        by: "w".to_owned(),
        at: gestured_at(),
        queue: "app".to_owned(),
        seen: "h9".to_owned(),
        seen_at: step.at,
        hand_off: None,
        taken_out: Vec::new(),
        own: Own {
            steps: vec![step],
            left: left.map(|left| Leaving { left, at: NOON }),
        },
    };
    pollster::block_on(store.inner.put_gesture(&record, None)).unwrap();
    let flight = Flight {
        key: branch(),
        gesture: other(),
        at: NOON.checked_sub(ago).unwrap(),
    };
    pollster::block_on(store.inner.put_flight(&flight, None)).unwrap();
}

/// The gesture the branch's record names in `store`.
fn holder(store: &Failing) -> GestureKey {
    pollster::block_on(store.inner.flight(&branch()))
        .unwrap()
        .unwrap()
        .value
        .gesture
}

#[test]
fn another_pull_request_s_step_of_unknown_end_on_the_branch_keeps_the_next_from_its_step() {
    let minute = SignedDuration::from_mins(1);
    for outcome in [Stepped::Calling, Stepped::Unsettled] {
        let store = healthy();
        flying(&store, (minute, outcome), None);
        let forge = github("h7", &[], 0);
        assert_eq!(
            applied("", (&store, &forge), true),
            [Next::Acted(Acted::Unsent(
                StepKind::Merge,
                FLOWN.to_owned()
            ))]
        );
        assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
        assert_eq!(steps(&store)[0].4, Stepped::Unsent);
        assert_eq!(holder(&store), other());
    }
}

#[test]
fn a_branch_whose_holder_settled_left_or_outlived_its_wait_is_claimed_and_stepped() {
    let minute = SignedDuration::from_mins(1);
    let held = [
        ((minute, Stepped::Took), None),
        ((minute, Stepped::Calling), Some(Left::Removed)),
        ((SignedDuration::from_hours(3), Stepped::Calling), None),
    ];
    for (step, left) in held {
        let store = healthy();
        flying(&store, step, left);
        let forge = github("h7", &[], 0);
        assert_eq!(
            applied("", (&store, &forge), true),
            [Next::Acted(Acted::Stepped(StepKind::Merge, Stepped::Took))],
            "{step:?} {left:?}"
        );
        assert_eq!(forge.carrying("write-value"), [MERGE]);
        assert_eq!(holder(&store), key());
    }
}

#[test]
fn a_branch_whose_record_could_not_be_read_or_another_run_wrote_first_takes_no_step() {
    for fault in [Fault::ReadsFlight, Fault::FlightConflicts] {
        let store = Failing { fault, ..healthy() };
        let forge = github("h7", &[], 0);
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
    let step = taken(StepKind::Update, ("h7", "b1"), true, Stepped::Calling);
    kept_step(&store, step.clone());
    let forge = github("h8", &["h7"], 0);
    assert_eq!(applied("", (&store, &forge), true), [Next::Held(step)]);
    assert_eq!(left(&store), None);
}
