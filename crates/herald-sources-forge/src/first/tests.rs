use std::collections::{BTreeMap, BTreeSet};

use herald_core::{Attribute, Draft, Identity, Kind, SIGNAL, Validators};
use jiff::Timestamp;

use super::*;

fn of(signal: Signal, identity: &str) -> Event {
    Event::normalise(Draft {
        identity: identity.to_owned(),
        kind: Kind::ISSUE,
        project: "r".to_owned(),
        title: "Crash on start".to_owned(),
        body: String::new(),
        links: BTreeMap::new(),
        attributes: BTreeMap::from([(
            SIGNAL.to_owned(),
            Attribute::Text(signal.name().to_owned()),
        )]),
        occurred: Timestamp::UNIX_EPOCH,
    })
    .unwrap()
}

fn taking(taken: &[Signal]) -> Signals {
    Signals {
        taken: taken.iter().copied().collect(),
        ..Signals::default()
    }
}

fn found(events: Vec<Event>) -> Polled {
    Polled {
        events,
        ..Polled::default()
    }
}

#[test]
fn a_poll_with_no_cursor_begins_every_signal_it_asks() {
    let signals = taking(&[Signal::Release, Signal::Issue]);
    let polled = signalled(found(Vec::new()), None, &signals);
    assert_eq!(polled.asked, signals.taken);
    assert_eq!(polled.begun, signals.taken);
}

#[test]
fn a_cursor_naming_the_signals_it_polled_begins_only_the_others() {
    let cursor = Cursor {
        polled: BTreeSet::from([Signal::Release]),
        listings: BTreeMap::from([(crate::issues::KEPT.to_owned(), Validators::default())]),
        ..Cursor::default()
    };
    let signals = taking(&[Signal::Release, Signal::Issue]);
    let polled = signalled(
        found(vec![of(Signal::Release, "a")]),
        Some(&cursor),
        &signals,
    );
    assert_eq!(polled.asked, signals.taken);
    assert_eq!(polled.begun, BTreeSet::from([Signal::Issue]));
}

#[test]
fn a_cursor_naming_no_signal_begins_one_it_keeps_nothing_of_whose_finds_are_all_unseen() {
    let cursor = Cursor {
        etag: Some("\"r\"".to_owned()),
        ..Cursor::default()
    };
    let signals = taking(&[Signal::Release, Signal::Issue, Signal::Alert]);
    let polled = signalled(
        found(vec![of(Signal::Release, "a"), of(Signal::Issue, "b")]),
        Some(&cursor),
        &signals,
    );
    assert_eq!(polled.begun, BTreeSet::from([Signal::Issue]));
}

#[test]
fn a_cursor_naming_no_signal_polled_one_whose_listing_it_keeps() {
    let cursor = Cursor {
        listings: BTreeMap::from([(crate::issues::KEPT.to_owned(), Validators::default())]),
        ..Cursor::default()
    };
    let polled = signalled(
        found(vec![of(Signal::Issue, "b")]),
        Some(&cursor),
        &taking(&[Signal::Issue]),
    );
    assert_eq!(polled.begun, BTreeSet::new());
}

#[test]
fn a_cursor_naming_no_signal_polled_one_it_has_seen_something_of() {
    let cursor = Cursor {
        seen: vec![Identity::new("b")],
        ..Cursor::default()
    };
    let polled = signalled(
        found(vec![of(Signal::Issue, "c"), of(Signal::Issue, "b")]),
        Some(&cursor),
        &taking(&[Signal::Issue]),
    );
    assert_eq!(polled.begun, BTreeSet::new());
}

#[test]
fn what_a_poll_keeps_of_each_signal_tells_a_cursor_naming_none_that_it_polled_it() {
    let checks = [
        (
            Signal::Release,
            Cursor {
                last_modified: Some("Wed, 18 Nov 2026 08:00:00 GMT".to_owned()),
                ..Cursor::default()
            },
        ),
        (
            Signal::Tag,
            Cursor {
                signals: BTreeMap::from([(Signal::Tag, Validators::default())]),
                ..Cursor::default()
            },
        ),
        (
            Signal::Run,
            Cursor {
                signals: BTreeMap::from([(Signal::Run, Validators::default())]),
                ..Cursor::default()
            },
        ),
        (
            Signal::Alert,
            Cursor {
                listings: BTreeMap::from([("alert/code".to_owned(), Validators::default())]),
                ..Cursor::default()
            },
        ),
        (
            Signal::PullRequest,
            Cursor {
                listings: BTreeMap::from([(crate::pulls::KEPT.to_owned(), Validators::default())]),
                ..Cursor::default()
            },
        ),
    ];
    for (signal, cursor) in checks {
        assert!(kept(&cursor, signal), "{signal:?}");
        assert!(!kept(&Cursor::default(), signal), "{signal:?}");
    }
    let deployed = Cursor {
        signals: BTreeMap::from([(Signal::Deployment, Validators::default())]),
        ..Cursor::default()
    };
    assert!(!kept(&deployed, Signal::Deployment));
}

#[test]
fn a_member_polled_together_with_a_cursor_naming_no_signal_has_polled_its_releases() {
    let signals = taking(&[Signal::Release, Signal::Tag]);
    let unseen = || found(vec![of(Signal::Release, "a/v2"), of(Signal::Tag, "a/t2")]);
    let before = Cursor::default();
    let together = signalled_together(unseen(), Some(&before), &signals);
    assert_eq!(together.begun, BTreeSet::from([Signal::Tag]));
    assert_eq!(together.asked, signals.taken);
    assert_eq!(
        signalled(unseen(), Some(&before), &signals).begun,
        signals.taken
    );
    let named = Cursor {
        polled: BTreeSet::from([Signal::Tag]),
        ..Cursor::default()
    };
    assert_eq!(
        signalled_together(unseen(), Some(&named), &signals).begun,
        BTreeSet::from([Signal::Release])
    );
    assert_eq!(
        signalled_together(unseen(), None, &signals).begun,
        signals.taken
    );
}
