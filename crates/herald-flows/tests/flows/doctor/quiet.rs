//! What doctor says of quiet hours: when each layer announces what they
//! held, and a report whose window begins inside them (ADR-0096).

use herald_config::{Config, load};
use herald_flows::{Cadence, Period, Rounds, doctor};
use jiff::SignedDuration;

use super::layer;
use crate::harness::*;

fn config(route: &str, report: &str) -> Config {
    sourced("[\"daily\"]", route, report)
}

/// A config whose route `team` takes `sources` and keeps `route`'s keys,
/// with the report `daily` written as `report`.
fn sourced(sources: &str, route: &str, report: &str) -> Config {
    let text = format!(
        r#"version = 1
[store]
kind = "sqlite"
[destinations.discord]
kind = "discord"
token = {{ secret = "HERALD_DISCORD_TOKEN" }}
[sources.open]
kind = "github"
repository = "o/open"
token = {{ secret = "HERALD_GITHUB_TOKEN" }}
[reports.daily]
{report}
[[routes]]
id = "team"
sources = {sources}
destination = "discord"
channel = "1566200000000000100"
template = "t"
private = true
{route}
[templates.t]
title = "{{{{ event.title }}}}"
body = "{{{{ event.body }}}}"
"#
    );
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &kinds(),
    )
    .unwrap()
}

fn notes(config: &Config, rounds: Rounds) -> Vec<String> {
    let mut here = layer(&["sqlite"]);
    here.rounds = rounds;
    doctor(
        config,
        &here,
        std::slice::from_ref(&here),
        &herald_flows::Here::default(),
    )
    .notes
}

#[test]
fn each_layer_says_when_it_announces_what_quiet_hours_held() {
    let quiet = config("quiet = { between = [\"19:00\", \"08:00\"] }", "");
    let cadence = Cadence {
        by: "the platform".into(),
        poll: Period::Every(SignedDuration::from_mins(5)),
        housekeep: Period::Every(SignedDuration::from_hours(1)),
    };
    for (rounds, said) in [
        (
            Rounds::Scheduled,
            "On the actions layer, herald server wakes when a route's quiet hours end and announces what they held then.",
        ),
        (
            Rounds::Workflow,
            "On the actions layer, what a route's quiet hours held is announced by the first scheduled herald poll or herald housekeep run after they end, or the first run for an event: as late as the workflow's cron leaves it.",
        ),
        (
            Rounds::Platform(Cadence {
                poll: Period::As("0 9 * * 1-5".to_owned()),
                ..cadence.clone()
            }),
            "On the actions layer, what a route's quiet hours held is announced at the first poll the platform asks for after they end, which polls as \"0 9 * * 1-5\" says.",
        ),
        (
            Rounds::Platform(cadence),
            "On the actions layer, what a route's quiet hours held is announced at the first poll the platform asks for after they end: up to 5m late.",
        ),
        (
            Rounds::Asked,
            "On the actions layer, what a route's quiet hours held is announced at the first POST /herald/round/poll, /herald/round/report or /herald/round/housekeep after they end.",
        ),
    ] {
        let notes = notes(&quiet, rounds);
        assert!(notes.iter().any(|note| note == said), "{notes:?}");
    }
    let unquiet = notes(&config("", ""), Rounds::Scheduled);
    assert!(
        !unquiet.iter().any(|note| note.contains("quiet hours")),
        "{unquiet:?}"
    );
}

#[test]
fn a_report_beginning_inside_every_naming_route_s_quiet_hours_is_named() {
    let said = "The report daily begins a window inside the quiet hours of every route naming it, so that window is announced when they end, at 10:00 UTC.";
    let inside = config(
        "quiet = { between = [\"07:00\", \"10:00\"] }",
        "at = \"09:00\"",
    );
    assert!(
        notes(&inside, Rounds::Scheduled)
            .iter()
            .any(|note| note == said)
    );
    for (route, report) in [
        (
            "quiet = { between = [\"10:00\", \"12:00\"] }",
            "at = \"09:00\"",
        ),
        ("", "at = \"09:00\""),
    ] {
        let notes = notes(&config(route, report), Rounds::Scheduled);
        assert!(
            !notes
                .iter()
                .any(|note| note.starts_with("The report daily begins")),
            "{route}: {notes:?}"
        );
    }
}

#[test]
fn a_report_its_routes_keep_urgent_begins_in_no_quiet_hours() {
    let urgent = sourced(
        "[\"daily\", \"open\"]",
        "quiet = { between = [\"07:00\", \"10:00\"], urgent = [\"report\"] }",
        "at = \"09:00\"",
    );
    let notes = notes(&urgent, Rounds::Scheduled);
    assert!(
        !notes
            .iter()
            .any(|note| note.starts_with("The report daily begins")),
        "{notes:?}"
    );
    assert!(
        notes.iter().any(|note| note.contains("quiet hours end")),
        "{notes:?}"
    );
}
