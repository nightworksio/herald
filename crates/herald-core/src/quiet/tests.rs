use std::collections::BTreeMap;

use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn time(hour: i8, minute: i8) -> Time {
    Time::constant(hour, minute, 0, 0)
}

fn window(from: Time, to: Time) -> QuietWindow {
    QuietWindow {
        from,
        to,
        days: Vec::new(),
        weekends: false,
        zone: TimeZone::UTC,
    }
}

fn quiet(windows: Vec<QuietWindow>) -> Quiet {
    Quiet {
        windows,
        deliver: QuietDeliver::One,
        urgent: Quiet::urgent_default(),
        most: QUIET_MOST,
        edits: QuietEdits::Send,
    }
}

fn until(quiet: &Quiet, now: &str) -> Option<String> {
    quiet.until(at(now)).map(|(until, _)| until.to_string())
}

const WEEKDAYS: [Weekday; 5] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
];

#[test]
fn a_window_across_midnight_holds_from_its_start_to_its_end_the_next_day() {
    let night = quiet(vec![window(time(19, 0), time(8, 0))]);
    assert_eq!(until(&night, "2026-12-01T18:59:59Z"), None);
    assert_eq!(
        until(&night, "2026-12-01T19:00:00Z").as_deref(),
        Some("2026-12-02T08:00:00Z")
    );
    assert_eq!(
        until(&night, "2026-12-02T07:59:59Z").as_deref(),
        Some("2026-12-02T08:00:00Z")
    );
    assert_eq!(until(&night, "2026-12-02T08:00:00Z"), None);
    assert_eq!(until(&night, "2026-12-02T12:00:00Z"), None);
}

#[test]
fn a_window_within_a_day_ends_that_day() {
    let lunch = quiet(vec![window(time(12, 0), time(13, 0))]);
    assert_eq!(
        until(&lunch, "2026-12-01T12:30:00Z").as_deref(),
        Some("2026-12-01T13:00:00Z")
    );
    assert_eq!(until(&lunch, "2026-12-01T13:00:00Z"), None);
    assert_eq!(until(&lunch, "2026-12-01T11:59:00Z"), None);
}

#[test]
fn a_window_begins_only_on_its_days() {
    let weeknights = quiet(vec![QuietWindow {
        days: WEEKDAYS.to_vec(),
        ..window(time(19, 0), time(8, 0))
    }]);
    assert_eq!(
        until(&weeknights, "2026-12-05T03:00:00Z").as_deref(),
        Some("2026-12-05T08:00:00Z"),
        "Friday's window runs into Saturday"
    );
    assert_eq!(until(&weeknights, "2026-12-05T20:00:00Z"), None);
    assert_eq!(until(&weeknights, "2026-12-07T03:00:00Z"), None);
    assert_eq!(
        until(&weeknights, "2026-12-07T20:00:00Z").as_deref(),
        Some("2026-12-08T08:00:00Z")
    );
}

#[test]
fn weekends_keep_saturday_and_sunday_quiet_and_join_the_nights_around_them() {
    let weeknights = quiet(vec![QuietWindow {
        days: WEEKDAYS.to_vec(),
        weekends: true,
        ..window(time(19, 0), time(8, 0))
    }]);
    for now in [
        "2026-12-04T19:00:00Z",
        "2026-12-05T12:00:00Z",
        "2026-12-06T23:00:00Z",
        "2026-12-07T07:00:00Z",
    ] {
        assert_eq!(
            until(&weeknights, now).as_deref(),
            Some("2026-12-07T08:00:00Z"),
            "{now} is in the weekend's quiet"
        );
    }
    assert_eq!(until(&weeknights, "2026-12-04T18:00:00Z"), None);
    assert_eq!(until(&weeknights, "2026-12-07T08:00:00Z"), None);
    let lunch = quiet(vec![QuietWindow {
        weekends: true,
        days: WEEKDAYS.to_vec(),
        ..window(time(12, 0), time(13, 0))
    }]);
    assert_eq!(
        until(&lunch, "2026-12-05T09:00:00Z").as_deref(),
        Some("2026-12-07T00:00:00Z")
    );
}

#[test]
fn windows_that_touch_or_overlap_join_and_quiet_without_end_ends_a_hold_later() {
    let joined = quiet(vec![
        window(time(19, 0), time(23, 0)),
        window(time(22, 0), time(2, 0)),
        window(time(2, 0), time(6, 0)),
    ]);
    assert_eq!(
        until(&joined, "2026-12-01T20:00:00Z").as_deref(),
        Some("2026-12-02T06:00:00Z")
    );
    let always = quiet(vec![
        window(time(0, 0), time(12, 0)),
        window(time(12, 0), time(0, 0)),
    ]);
    assert_eq!(
        until(&always, "2026-12-01T10:00:00Z").as_deref(),
        Some("2026-12-08T10:00:00Z")
    );
    assert_eq!(until(&quiet(Vec::new()), "2026-12-01T10:00:00Z"), None);
}

#[test]
fn only_events_urgent_leaves_out_are_held() {
    let release = crate::event::tests::event();
    let alert = Event::normalise(crate::Draft {
        kind: Kind::ALERT,
        attributes: BTreeMap::new(),
        ..crate::event::tests::draft()
    })
    .unwrap();
    let mut night = quiet(vec![window(time(19, 0), time(8, 0))]);
    assert!(!night.holds(&alert));
    assert!(night.holds(&release));
    assert!(!night.may_hold(&Kind::ALERT));
    night.urgent = vec![Urgent::Kind(Kind::RELEASE)];
    assert!(night.holds(&alert));
    assert!(!night.holds(&release));
    let gate = Match {
        projects: vec![crate::Glob::new("php-mutation-gate").unwrap()],
        ..Match::default()
    };
    night.urgent = vec![Urgent::Matching(gate)];
    assert!(!night.holds(&release));
    assert!(night.may_hold(&Kind::RELEASE));
    let other = Event::normalise(crate::Draft {
        project: "herald".to_owned(),
        ..crate::event::tests::draft()
    })
    .unwrap();
    assert!(night.holds(&other));
}

#[test]
fn the_end_is_told_as_its_wall_clock_time_in_its_zone() {
    assert_eq!(
        told_until(at("2026-12-02T08:05:00Z"), &TimeZone::UTC),
        "08:05 UTC"
    );
}

#[cfg(feature = "tzdb")]
#[test]
fn a_named_zone_reads_its_wall_clock_through_a_change_of_offset() {
    let amsterdam = crate::report::zone("Europe/Amsterdam").unwrap();
    let night = quiet(vec![QuietWindow {
        zone: amsterdam.clone(),
        ..window(time(19, 0), time(8, 0))
    }]);
    let (end, zone) = night.until(at("2026-12-01T20:00:00Z")).unwrap();
    assert_eq!(end, at("2026-12-02T07:00:00Z"));
    assert_eq!(told_until(end, zone), "08:00 Europe/Amsterdam");
    assert_eq!(
        until(&night, "2026-07-01T20:00:00Z").as_deref(),
        Some("2026-07-02T06:00:00Z")
    );
    let small_hours = quiet(vec![QuietWindow {
        zone: amsterdam,
        ..window(time(2, 30), time(2, 45))
    }]);
    assert_eq!(
        until(&small_hours, "2026-03-29T01:31:00Z").as_deref(),
        Some("2026-03-29T01:45:00Z"),
        "a skipped time is met once the clock passes it"
    );
    assert_eq!(
        until(&small_hours, "2026-10-25T00:31:00Z").as_deref(),
        Some("2026-10-25T00:45:00Z"),
        "a repeated time is met at its first passing"
    );
    assert_eq!(until(&small_hours, "2026-10-25T01:31:00Z"), None);
}
