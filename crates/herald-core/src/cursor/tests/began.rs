use super::*;

fn fixed(identity: &str, signal: Option<Signal>, second: i64) -> Event {
    let mut attributes = crate::versioned("v1", false);
    if let Some(signal) = signal {
        attributes.insert(
            crate::SIGNAL.to_owned(),
            crate::Attribute::Text(signal.name().to_owned()),
        );
    }
    Event::normalise(Draft {
        identity: identity.to_owned(),
        attributes,
        occurred: Timestamp::constant(second, 0),
        ..draft()
    })
    .unwrap()
    .at_fixed_time()
}

#[test]
fn what_is_told_by_identity_alone_is_kept_ahead_of_every_event_of_a_fixed_time() {
    let advanced = Cursor {
        seen: vec![Identity::new("old")],
        ..Cursor::default()
    }
    .advanced(
        &Polled {
            events: vec![fixed("f2", None, 20), event("u"), fixed("f1", None, 10)],
            passed: vec![Identity::new("p")],
            unread: vec![Identity::new("r")],
            listed: vec![Identity::new("l"), Identity::new("u")],
            ..Polled::default()
        },
        5,
    );
    assert_eq!(
        advanced.seen,
        ["u", "p", "r", "l", "f2"].map(Identity::new).to_vec()
    );
}

#[test]
fn a_poll_tells_an_event_of_a_fixed_time_before_its_first_find_as_old_by_that_time() {
    let first = Cursor::default().advanced(
        &Polled {
            events: vec![fixed("b", None, 200), fixed("a", None, 100)],
            ..Polled::default()
        },
        1,
    );
    assert_eq!(first.seen, [Identity::new("b")]);
    assert_eq!(first.began, Some(Timestamp::constant(200, 0)));
    assert!(!first.told_old(&fixed("at", None, 200), None));
    assert!(first.told_old(&fixed("before", None, 199), None));
    let oldest = Some(Timestamp::constant(300, 0));
    assert!(!first.told_old(&fixed("at_oldest", None, 300), oldest));
    assert!(first.told_old(&fixed("past_oldest", None, 299), oldest));
    let found = vec![
        fixed("c", None, 300),
        fixed("b", None, 200),
        fixed("a", None, 100),
    ];
    assert_eq!(
        identities(&fresh(Some(&first), found.clone(), (0, &BTreeSet::new()))),
        ["c"]
    );
    let untimed = vec![event("a")];
    assert_eq!(
        identities(&fresh(Some(&first), untimed, (0, &BTreeSet::new()))),
        ["a"]
    );
    let later = first.advanced(
        &Polled {
            events: found,
            ..Polled::default()
        },
        1,
    );
    assert_eq!(later.began, Some(Timestamp::constant(200, 0)));
}

#[test]
fn each_signal_begins_to_be_told_by_time_at_the_first_poll_that_finds_it() {
    let first = Cursor::default().advanced(
        &Polled {
            events: vec![fixed("r2", Some(Signal::Release), 200)],
            ..Polled::default()
        },
        500,
    );
    assert_eq!(
        first.signals_began,
        BTreeMap::from([(Signal::Release, Timestamp::constant(200, 0))])
    );
    assert_eq!(first.began, None);
    let pull = fixed("p1", Some(Signal::PullRequest), 100);
    assert!(!first.told_old(&pull, None));
    let begun = BTreeSet::from([Signal::PullRequest]);
    assert_eq!(
        identities(&fresh(Some(&first), vec![pull.clone()], (1, &begun))),
        ["p1"]
    );
    let second = first.advanced(
        &Polled {
            events: vec![fixed("p2", Some(Signal::PullRequest), 150), pull],
            ..Polled::default()
        },
        1,
    );
    assert_eq!(
        second.signals_began.get(&Signal::PullRequest),
        Some(&Timestamp::constant(150, 0))
    );
    assert!(second.told_old(&fixed("p1", Some(Signal::PullRequest), 100), None));
    assert!(!second.told_old(&fixed("p3", Some(Signal::PullRequest), 160), None));
    assert!(second.told_old(&fixed("r1", Some(Signal::Release), 199), None));
}

#[test]
fn an_event_of_a_fixed_time_older_than_the_ledger_keeps_is_never_fresh_once_the_source_was_polled()
{
    let cursor = Cursor::default();
    let oldest = Some(Timestamp::constant(1_000, 0));
    let found = vec![
        fixed("new", None, 2_000),
        fixed("forgotten", None, 500),
        event("untimed"),
    ];
    assert_eq!(
        identities(&fresh_since(
            Some(&cursor),
            found.clone(),
            (0, &BTreeSet::new()),
            oldest
        )),
        ["new", "untimed"]
    );
    assert_eq!(
        identities(&fresh_since(None, found, (3, &BTreeSet::new()), oldest)),
        ["new", "forgotten", "untimed"]
    );
}
