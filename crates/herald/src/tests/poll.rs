use lunarlight_http::Method;

use super::world::*;
use crate::*;

#[test]
fn a_poll_remembers_what_it_first_finds_and_announces_what_is_new() {
    let setup = setup(CONFIG);
    let world = World::default();
    forge(&world, (200, &["v1"]));
    let first = herald(&setup, &world, &POLL);
    assert_eq!(
        (first.code, first.out.as_str(), first.err.as_str()),
        (
            DONE,
            "cli: first poll found 1; 0 announced, as backfill asks\n",
            ""
        )
    );
    forge(&world, (200, &["v2", "v1"]));
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        )],
    );
    let later = herald(&setup, &world, &POLL);
    assert_eq!(
        (later.code, later.out.as_str()),
        (
            DONE,
            "cli: 2 found, 1 new\ncli v2: releases: announced (post)\n"
        )
    );
    forge(&world, (304, &[]));
    let unchanged = herald(&setup, &world, &POLL);
    assert_eq!(unchanged.out, "cli: unchanged since the last poll\n");
}

/// The line of `herald status`'s `out` that says how the source `cli`
/// stands; empty where it names none.
fn standing(out: &str) -> &str {
    out.lines()
        .find(|line| line.starts_with("sources.cli: "))
        .unwrap_or_default()
}

#[test]
fn a_poll_that_stops_says_what_the_next_poll_does() {
    let setup = setup(CONFIG);
    let world = World::default();
    forge(&world, (200, &["v1"]));
    world.state.lock().unwrap().failing = Some(Method::Put);
    let unkept = herald(&setup, &world, &POLL);
    assert_eq!(
        (unkept.code, unkept.out.as_str()),
        (
            STOPPED,
            "cli: first poll found 1; 0 announced, as backfill asks; the cursor stays where it was: the store could not be reached: the forge answered with a status that is no answer to what was asked (500). The next poll offers them again. How many of its polls in a row failed is not known, as the store could not be reached: the forge answered with a status that is no answer to what was asked (500), so the run fails.\n"
        )
    );
    world.state.lock().unwrap().failing = None;
    assert_eq!(herald(&setup, &world, &POLL).code, DONE);
    forge(&world, (200, &["v2", "v1"]));
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            403,
            r#"{"code":50013,"message":"Missing Permissions"}"#,
        )],
    );
    let refused = herald(&setup, &world, &POLL);
    assert_eq!(refused.code, STOPPED);
    assert!(
        refused
            .out
            .starts_with("cli: 2 found, 1 new; a route stopped, so the next poll offers them again\ncli v2: releases: stopped: Discord refused it with 403: 50013 Missing Permissions: herald cannot post each announcement without Send Messages in the channel; herald doctor --online names each permission the route lacks; check what herald's credential is allowed to do there"),
        "{}",
        refused.out
    );
    world
        .state
        .lock()
        .unwrap()
        .forge
        .insert(REPOSITORY.to_owned(), (502, "{}".to_owned()));
    let stopped =
        "cli: stopped: GitHub's repository was answered with 502. The next poll asks again.";
    for polls in 1..3 {
        let unread = herald(&setup, &world, &POLL);
        assert_eq!(
            (unread.code, unread.out),
            (
                DONE,
                format!(
                    "{stopped} {polls} of its polls in a row failed; the run fails once 3 do.\n"
                )
            )
        );
    }
    let unread = herald(&setup, &world, &POLL);
    assert_eq!(
        (unread.code, unread.out),
        (
            STOPPED,
            format!(
                "{stopped} 3 of its polls in a row failed, as many as [run] failing_polls lets, so the run fails.\n"
            )
        )
    );
    let shown = herald(&setup, &world, &["status"]);
    let failing = standing(&shown.out);
    assert!(
        failing.starts_with("sources.cli: 3 of its polls in a row failed, the first at ")
            && failing.ends_with("; as many as [run] failing_polls lets, so its runs fail."),
        "{}",
        shown.out
    );
    world
        .state
        .lock()
        .unwrap()
        .forge
        .insert(REPOSITORY.to_owned(), (401, "{}".to_owned()));
    let denied = herald(&setup, &world, &POLL);
    assert_eq!(
        (denied.code, denied.out.as_str()),
        (
            STOPPED,
            "cli: stopped: GitHub's repository was answered with 401; check the credential herald sends, and that it has not expired. The next poll asks again. A later poll is refused the same way until the config or its token changes, so the run fails at once.\n"
        )
    );
    let shown = herald(&setup, &world, &["status"]);
    let refused = standing(&shown.out);
    assert!(
        refused.starts_with("sources.cli: 4 of its polls in a row failed, the first at ")
            && refused.ends_with("; its forge refused the last with 401, as it refuses each later poll until the config or its token changes, so its runs fail at once."),
        "{}",
        shown.out
    );
    assert_eq!(shown.code, STOPPED);
}

#[test]
fn a_repository_a_source_waits_for_is_read_again_and_never_fails_the_run() {
    let setup = setup(&CONFIG.replace(
        "repository = \"cli/cli\"\n",
        "repository = \"cli/cli\"\nmissing = \"wait\"\n",
    ));
    let world = World::default();
    forge(&world, (200, &["v1"]));
    world
        .state
        .lock()
        .unwrap()
        .forge
        .insert(REPOSITORY.to_owned(), (404, "{}".to_owned()));
    for _ in 0..4 {
        let waited = herald(&setup, &world, &POLL);
        assert_eq!(
            (waited.code, waited.out.as_str()),
            (
                DONE,
                "cli: GitHub's repository was not found. The next poll reads it again, as missing = \"wait\" says.\n"
            )
        );
    }
    forge(&world, (200, &["v1"]));
    let found = herald(&setup, &world, &POLL);
    assert_eq!(
        (found.code, found.out.as_str()),
        (
            DONE,
            "cli: first poll found 1; 0 announced, as backfill asks\n"
        )
    );
}

#[test]
fn a_config_without_sources_has_nothing_to_poll() {
    let sourceless = "version = 1\n[store]\nkind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }\n[destinations.discord]\nkind = \"discord\"\ntoken = { secret = \"HERALD_DISCORD_TOKEN\" }\n";
    let idle = herald(&setup(sourceless), &World::default(), &POLL);
    assert_eq!(
        (idle.code, idle.out.as_str(), idle.err.as_str()),
        (DONE, "The config names no source to poll.\n", "")
    );
}

#[test]
fn a_poll_at_the_debug_level_first_says_what_it_read_as_counts_alone() {
    let setup = setup(CONFIG);
    let world = World::default();
    forge(&world, (200, &["v1"]));
    let debugged = herald(&setup, &world, &["poll", "--log-level", "debug"]);
    assert_eq!(
        debugged.out.lines().next(),
        Some("herald read its config: sources 1, routes 1, destinations 1, store git-branch"),
        "{}",
        debugged.out
    );
    let lines: Vec<&str> = debugged.out.lines().collect();
    assert!(
        lines.contains(&"cli: seen and remembered: 1"),
        "{}",
        debugged.out
    );
    let requested: Vec<&&str> = lines
        .iter()
        .filter(|line| line.starts_with("GET ") || line.starts_with("PUT "))
        .collect();
    assert!(!requested.is_empty(), "{}", debugged.out);
    for line in requested {
        assert!(line.ends_with(" ms") && !line.contains('/'), "{line}");
    }
    assert!(
        lines
            .last()
            .is_some_and(|line| line.starts_with("store git-branch: cursors read ")),
        "{}",
        debugged.out
    );
    let world = World::default();
    forge(&world, (200, &["v1"]));
    let told = herald(&setup, &world, &["poll"]);
    assert!(!told.out.contains("herald read its config"), "{}", told.out);
}

#[test]
fn a_poll_at_the_error_level_writes_nothing_where_nothing_failed() {
    let setup = setup(CONFIG);
    let world = World::default();
    forge(&world, (200, &["v1"]));
    let quiet = herald(&setup, &world, &["poll", "--log-level", "error"]);
    assert_eq!((quiet.code, quiet.out.as_str()), (DONE, ""));
}

#[test]
fn a_poll_whose_deadline_passes_while_it_waits_says_the_next_poll_takes_the_rest() {
    let setup = setup(&format!(
        "{CONFIG}[run]\ndeadline = \"11s\"\n[http]\nretries = 1\nretry_wait = \"2s\"\n"
    ));
    let world = World::default();
    forge(&world, (200, &["v1"]));
    world
        .state
        .lock()
        .unwrap()
        .unanswered
        .push("/contents/_cursors/_cli%252Ejson/value?ref=herald-state".to_owned());
    let late = herald_paced(&setup, &world, &POLL);
    assert_eq!(late.code, DONE, "{}", late.out);
    assert!(
        late.out.contains(
            "The poll stopped at its deadline, 11s after it began; the rest waits for the next poll.\n"
        ),
        "{}",
        late.out
    );
}

/// The release a round in these tests announced.
fn release() -> herald_core::Event {
    herald_core::Event::normalise(herald_core::Draft {
        identity: "github.com/1/v1.0.0".to_owned(),
        kind: herald_core::Kind::RELEASE,
        project: "cli".to_owned(),
        title: "cli v1.0.0".to_owned(),
        body: String::new(),
        links: [("release".to_owned(), "https://example.org/r".to_owned())].into(),
        attributes: herald_core::versioned("v1.0.0".to_owned(), false),
        occurred: jiff::Timestamp::UNIX_EPOCH,
    })
    .unwrap()
}

#[test]
fn a_round_stops_where_it_or_a_route_it_released_or_withdrew_through_stopped() {
    use herald_core::{Identity, RouteId};
    use herald_flows::{Announced, Fresh, Outcome, Remembered, Stop, Sweep, Swept};
    use jiff::SignedDuration;

    let event = release();
    let routed = |outcome: Outcome| {
        vec![Announced {
            route: RouteId::new("releases"),
            outcome,
        }]
    };
    let stop = || Outcome::Stopped {
        landed: Vec::new(),
        remaining: Vec::new(),
        reason: Stop::Store("down".to_owned()),
    };
    let released = |outcome| Sweep::Released {
        announced: vec![Fresh {
            event: event.clone(),
            announced: routed(outcome),
            held: None,
        }],
        withheld: None,
    };
    let failed = |polls| Sweep::Failed {
        sweep: Box::new(Sweep::Stopped(Stop::Store("down".to_owned()))),
        polls,
        most: 3,
    };
    let withdrawn = |outcome| Sweep::Withdrawn {
        identity: Identity::new("github.com/1/v1.0.0"),
        announced: routed(outcome),
    };
    let limit = || Stop::Limit("the run's time ran out".to_owned());
    let limited = || Outcome::Stopped {
        landed: Vec::new(),
        remaining: Vec::new(),
        reason: limit(),
    };
    let polled = |outcome| Sweep::Polled {
        first: false,
        begun: std::collections::BTreeSet::new(),
        cut: false,
        found: 1,
        announced: vec![Fresh {
            event: event.clone(),
            announced: routed(outcome),
            held: None,
        }],
        cursor: Remembered::Limited(limit()),
        remembers: 0,
    };
    for (sweep, stops) in [
        (Sweep::Stopped(Stop::Store("down".to_owned())), true),
        (Sweep::Stopped(limit()), false),
        (released(stop()), true),
        (released(limited()), false),
        (released(Outcome::AlreadyAnnounced), false),
        (withdrawn(stop()), true),
        (withdrawn(limited()), false),
        (withdrawn(Outcome::AlreadyAnnounced), false),
        (polled(limited()), false),
        (polled(stop()), true),
        (Sweep::Unchanged, false),
        (
            Sweep::Missing("GitHub's repository was not found".to_owned()),
            false,
        ),
        (failed(Ok(2)), false),
        (failed(Ok(3)), true),
        (failed(Err("down".to_owned())), true),
    ] {
        assert_eq!(halted(&sweep), stops, "{sweep:?}");
    }
    let swept = |outcome| Swept {
        source: herald_core::SourceName::new("cli"),
        member: None,
        outcome,
    };
    assert_eq!(stopped_by(&[swept(polled(limited()))]), DONE);
    assert_eq!(stopped_by(&[swept(polled(stop()))]), STOPPED);
    let began = jiff::Timestamp::UNIX_EPOCH;
    let run = (SignedDuration::from_mins(5), SignedDuration::from_secs(10));
    let past = (began, began + SignedDuration::from_secs(290));
    let within = (began, began + SignedDuration::from_secs(289));
    assert_eq!(
        deadline_told(&[swept(Sweep::Unchanged), swept(polled(stop()))], past, run).as_deref(),
        Some(
            "The poll stopped at its deadline, 5m after it began; the rest waits for the next poll."
        )
    );
    assert!(deadline_told(&[swept(Sweep::Stopped(limit()))], past, run).is_some());
    assert_eq!(
        deadline_told(&[swept(Sweep::Stopped(limit()))], within, run),
        None
    );
    assert_eq!(deadline_told(&[swept(Sweep::Unchanged)], past, run), None);
}
