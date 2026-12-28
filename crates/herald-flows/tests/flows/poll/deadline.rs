//! A poll that meets its run's limit, before an event or within a route,
//! takes no more events, keeps its cursor and writes what it did before it
//! stops; a poll keeps what each project last announced once, and tells
//! each source as it finishes (ADR-0133).

use std::sync::Mutex;

use herald_core::RunKind;
use herald_flows::{Budget, Entries, Missed, Recorded, RefusalCounts, Requests, Swept, poll_heard};
use herald_ports::{Activity as _, Subscriptions as _};
use herald_testing::FakeSecrets;

use crate::activitypub::{follower, toml_text};

use super::*;

/// What the config's one source did, polled once through `script` within
/// `budget`, its activity entries written only where the poll stopped
/// short; each sweep heard as it was done, as the poll ends with it.
fn polled(config: &Config, store: &Failing, script: &Script, budget: Budget<'_>) -> Sweep {
    polled_with(config, (store, &secrets()), script, budget)
}

/// [`polled`], the config's secrets read from `secrets`.
fn polled_with(
    config: &Config,
    (store, secrets): (&Failing, &FakeSecrets),
    script: &Script,
    budget: Budget<'_>,
) -> Sweep {
    let prepared = pollster::block_on(prepare(config, secrets, &FakeMacs, Uses::Polls)).unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let clock = FakeClock::at(NOON);
    let (entries, missed, refusing) = (
        Entries::default(),
        Missed::default(),
        RefusalCounts::default(),
    );
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: Some(Recorded {
            run: RunKind::Poll,
            entries: &entries,
            missed: &missed,
            refusing: &refusing,
        }),
        store,
        clock: &clock,
        signer: &FakeMacs,
        budget,
    };
    let heard = Mutex::new(Vec::new());
    let mut swept = pollster::block_on(poll_heard(
        (config, &connected, &ports),
        &herald_testing::FakeVerifier,
        "r1",
        &|swept: &Swept| heard.lock().unwrap().push(swept.clone()),
    ));
    assert_eq!(
        heard.into_inner().unwrap(),
        swept,
        "each sweep is heard as it is done"
    );
    assert_eq!(missed.taken(), None);
    assert_eq!(swept.len(), 1);
    swept.remove(0).outcome
}

/// The versions of the events `swept` announced, and what the route did
/// with each.
fn taken(swept: &Sweep) -> Vec<(Option<&str>, &Outcome)> {
    let Sweep::Polled { announced, .. } = swept else {
        panic!("the source was not polled: {swept:?}");
    };
    announced
        .iter()
        .map(|fresh| (fresh.event.version(), &fresh.announced[0].outcome))
        .collect()
}

fn entries(store: &Failing) -> Vec<String> {
    pollster::block_on(store.inner.activity_days())
        .unwrap()
        .into_iter()
        .flat_map(|day| day.entries)
        .filter_map(|entry| match entry.did {
            herald_core::Happening::Event { identity, .. } => Some(identity),
            herald_core::Happening::Press { .. } => None,
        })
        .collect()
}

#[test]
fn a_poll_past_its_limit_takes_no_more_events_keeps_its_cursor_and_what_it_did() {
    let store = healthy();
    let config = backfilled(config(""), 2);
    let body = releases(&["v2", "v1"]);
    let mut answers = vec![(RELEASES, 200, body.as_str()), REPOSITORY];
    answers.extend(announced());
    let script = Script::answering(&answers);
    let budget = Budget {
        requests: Some(Requests {
            made: script.made(),
            from: 0,
            most: answers.len(),
            spare: 0,
        }),
        ..Budget::UNBOUNDED
    };
    let swept = polled(&config, &store, &script, budget);
    assert_eq!(
        taken(&swept),
        [(Some("v1"), &Outcome::Sent { steps: all() })]
    );
    let Sweep::Polled {
        cursor: Remembered::Limited(Stop::Limit(why)),
        ..
    } = &swept
    else {
        panic!("the cursor did not stay for the run's limit: {swept:?}");
    };
    assert!(why.contains("outbound requests the host allows"), "{why}");
    assert_eq!(cursor(&store), None);
    assert_eq!(
        entries(&store),
        ["github.com/1/v1"],
        "what the poll did is written before it stops"
    );
    let mut rest = vec![(RELEASES, 200, body.as_str()), REPOSITORY];
    rest.extend(announced());
    let next = polled(
        &config,
        &store,
        &Script::answering(&rest),
        Budget::UNBOUNDED,
    );
    assert_eq!(
        taken(&next),
        [
            (Some("v1"), &Outcome::AlreadyAnnounced),
            (Some("v2"), &Outcome::Sent { steps: all() })
        ]
    );
    assert_eq!(cursor(&store).unwrap().seen, seen(&["v2", "v1"]));
}

#[test]
fn a_route_stopped_by_the_limit_stops_the_poll_s_other_events_too() {
    let store = healthy();
    let body = releases(&["v2", "v1"]);
    let mut answers = vec![(RELEASES, 200, body.as_str()), REPOSITORY];
    answers.extend(announced());
    let script = Script::answering(&answers);
    let budget = Budget {
        requests: Some(Requests {
            made: script.made(),
            from: 0,
            most: 3,
            spare: 0,
        }),
        ..Budget::UNBOUNDED
    };
    let swept = polled(&backfilled(config(""), 2), &store, &script, budget);
    let taken = taken(&swept);
    assert!(
        matches!(
            taken.as_slice(),
            [(
                Some("v1"),
                Outcome::Stopped {
                    reason: Stop::Limit(_),
                    ..
                }
            )]
        ),
        "{swept:?}"
    );
    assert!(
        matches!(
            swept,
            Sweep::Polled {
                cursor: Remembered::Limited(Stop::Limit(_)),
                ..
            }
        ),
        "{swept:?}"
    );
    assert_eq!(cursor(&store), None);
    assert_eq!(entries(&store), ["github.com/1/v1"]);
}

#[test]
fn a_route_whose_deliveries_outrun_the_limit_stops_the_poll_s_other_events_too() {
    let store = healthy();
    for (who, inbox) in [
        (
            "https://social.example/users/ana",
            "https://social.example/inbox",
        ),
        (
            "https://other.example/users/cy",
            "https://other.example/inbox",
        ),
    ] {
        pollster::block_on(store.subscribe(&follower("php-mutation-gate", who, Some(inbox))))
            .unwrap();
    }
    let text = toml_text().replace(
        "repository = \"o/r\"",
        "repository = \"nightworksio/php-mutation-gate\"",
    );
    let config = herald_config::load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let body = releases(&["v2", "v1"]);
    let script = Script::answering(&[(RELEASES, 200, body.as_str()), REPOSITORY]);
    let budget = Budget {
        requests: Some(Requests {
            made: script.made(),
            from: 0,
            most: 3,
            spare: 0,
        }),
        ..Budget::UNBOUNDED
    };
    let secrets =
        FakeSecrets::default().with("HERALD_ACTIVITYPUB_KEY", &herald_testing::rsa_pem(1));
    let swept = polled_with(&backfilled(config, 2), (&store, &secrets), &script, budget);
    assert!(
        matches!(
            taken(&swept).as_slice(),
            [(
                Some("v1"),
                Outcome::Stopped {
                    reason: Stop::Limit(_),
                    ..
                }
            )]
        ),
        "{swept:?}"
    );
    assert!(
        matches!(
            swept,
            Sweep::Polled {
                cursor: Remembered::Limited(Stop::Limit(_)),
                ..
            }
        ),
        "{swept:?}"
    );
}

#[test]
fn a_poll_keeps_what_a_project_last_announced_once_for_all_its_events() {
    let store = healthy();
    let body = releases(&["v2", "v1"]);
    let mut answers = vec![(RELEASES, 200, body.as_str()), REPOSITORY];
    answers.extend(announced());
    answers.extend(announced().into_iter().filter(|answer| *answer != WHO));
    let swept = polled(
        &backfilled(config(""), 2),
        &store,
        &Script::answering(&answers),
        Budget::UNBOUNDED,
    );
    assert!(
        matches!(
            swept,
            Sweep::Polled {
                cursor: Remembered::Advanced,
                ..
            }
        ),
        "{swept:?}"
    );
    let latest = pollster::block_on(store.inner.latest("php-mutation-gate"))
        .unwrap()
        .unwrap();
    assert_eq!(latest.version.0, 1, "one write for both events");
    assert!(
        latest.value.newest.is(&Identity::new("github.com/1/v2")),
        "{latest:?}"
    );
}

#[test]
fn a_poll_that_cannot_keep_what_a_project_last_announced_leaves_its_cursor() {
    let store = Failing {
        fault: Fault::LatestConflicts,
        ..healthy()
    };
    let body = releases(&["v1"]);
    let mut answers = vec![(RELEASES, 200, body.as_str()), REPOSITORY];
    answers.extend(announced());
    let swept = polled(
        &backfilled(config(""), 1),
        &store,
        &Script::answering(&answers),
        Budget::UNBOUNDED,
    );
    assert_eq!(
        taken(&swept),
        [(Some("v1"), &Outcome::Sent { steps: all() })]
    );
    assert!(
        matches!(
            &swept,
            Sweep::Polled {
                cursor: Remembered::Failed(Stop::Store(why)),
                ..
            } if why == "what php-mutation-gate last announced changed under each of 3 writes"
        ),
        "{swept:?}"
    );
    assert_eq!(cursor(&store), None);
}
