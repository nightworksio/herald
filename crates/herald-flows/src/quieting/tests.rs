use std::collections::BTreeMap;

use herald_core::{Attribute, Draft, EDITED, Kind, QUIET_MOST, QuietDeliver, QuietWindow};
use jiff::civil::Time;
use jiff::tz::TimeZone;

use super::*;

fn event(kind: Kind, edited: bool) -> Event {
    let attributes = if edited {
        BTreeMap::from([(EDITED.to_owned(), Attribute::Flag(true))])
    } else {
        BTreeMap::new()
    };
    Event::normalise(Draft {
        identity: "v1".to_owned(),
        kind,
        project: "gate".to_owned(),
        title: "gate v1".to_owned(),
        body: String::new(),
        links: BTreeMap::new(),
        attributes,
        occurred: Timestamp::UNIX_EPOCH,
    })
    .unwrap()
}

fn quiet(edits: QuietEdits) -> Quiet {
    Quiet {
        windows: vec![QuietWindow {
            from: Time::constant(19, 0, 0, 0),
            to: Time::constant(8, 0, 0, 0),
            days: Vec::new(),
            weekends: false,
            zone: TimeZone::UTC,
        }],
        deliver: QuietDeliver::One,
        urgent: Quiet::urgent_default(),
        most: QUIET_MOST,
        edits,
    }
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn first(kind: Kind, edited: bool) -> HeldEvent {
    HeldEvent {
        source: SourceName::new("gate"),
        member: Some("7".to_owned()),
        event: event(kind, edited),
    }
}

#[test]
fn a_record_opens_inside_quiet_hours_for_a_kind_they_hold() {
    let hold = hold_of(&RouteId::new("night"), &Identity::new("v1"));
    let release = first(Kind::RELEASE, false);
    let record = opened(
        &quiet(QuietEdits::Send),
        &hold,
        &release,
        at("2026-12-01T20:00:00Z"),
    )
    .unwrap();
    assert_eq!(record.hold, hold);
    assert_eq!(record.events, vec![release.clone()]);
    assert_eq!(record.opened, at("2026-12-01T20:00:00Z"));
    assert_eq!(record.due, at("2026-12-02T08:00:00Z"));
    assert_eq!((record.closed, record.landed), (None, false));
    assert_eq!(
        opened(
            &quiet(QuietEdits::Send),
            &hold,
            &release,
            at("2026-12-01T12:00:00Z")
        ),
        None
    );
    let alert = first(Kind::ALERT, false);
    assert_eq!(
        opened(
            &quiet(QuietEdits::Send),
            &hold,
            &alert,
            at("2026-12-01T20:00:00Z")
        ),
        None
    );
}

#[test]
fn an_edit_is_held_only_where_edits_are_held() {
    let hold = hold_of(&RouteId::new("night"), &Identity::new("v1"));
    let edit = first(Kind::RELEASE, true);
    let night = at("2026-12-01T20:00:00Z");
    assert_eq!(opened(&quiet(QuietEdits::Send), &hold, &edit, night), None);
    assert!(opened(&quiet(QuietEdits::Hold), &hold, &edit, night).is_some());
}

#[test]
fn the_end_is_told_in_the_zone_of_the_window_ending_then() {
    let night = quiet(QuietEdits::Send);
    assert_eq!(told(&night, at("2026-12-02T08:00:00Z")), "08:00 UTC");
    assert_eq!(
        told(
            &Quiet {
                windows: Vec::new(),
                ..night
            },
            at("2026-12-02T08:00:00Z")
        ),
        "08:00 UTC"
    );
}

#[test]
fn the_end_is_told_in_the_zone_of_the_window_that_ends_then_among_several() {
    let amsterdam = herald_core::zone("Europe/Amsterdam").unwrap();
    let two = Quiet {
        windows: vec![
            QuietWindow {
                from: Time::constant(6, 0, 0, 0),
                to: Time::constant(7, 0, 0, 0),
                days: Vec::new(),
                weekends: false,
                zone: TimeZone::UTC,
            },
            QuietWindow {
                from: Time::constant(22, 0, 0, 0),
                to: Time::constant(23, 0, 0, 0),
                days: Vec::new(),
                weekends: false,
                zone: amsterdam,
            },
        ],
        ..quiet(QuietEdits::Send)
    };
    assert_eq!(
        told(&two, at("2026-12-01T22:00:00Z")),
        "23:00 Europe/Amsterdam"
    );
    assert_eq!(told(&two, at("2026-12-01T07:00:00Z")), "07:00 UTC");
}
