//! What a run did, kept in the activity record of its UTC day: each event
//! and what each route did with it, and each inbound request refused for
//! its signature or as a replay; never what an event said (ADR-0099).

use herald_core::{
    ActivityBounds, ActivityDay, Happened, Happening, OfRepository, Routed, Routing, RunKind,
    Unadmitted, Visibility,
};
use herald_flows::{
    Announced, Job, Missed, Outcome, Ports, Recorded, announce, entries_kept, prepare,
};
use herald_ports::Activity as _;
use herald_testing::{FakeClock, FakeSigner};

use crate::harness::*;
use crate::serving::{EVENT, World, hooked, signed};

fn script() -> Script {
    Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS])
}

/// `event`, from `source`, announced by a poll that keeps its entries
/// heard by `missed`.
fn polled(
    config: &herald_config::Config,
    store: &Failing,
    (source, version): (&str, &str),
    missed: &Missed,
) -> Vec<Announced> {
    let prepared = pollster::block_on(prepare(
        config,
        &secrets(),
        &FakeSigner,
        herald_config::Uses::Polls,
    ))
    .unwrap();
    let script = script();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        store,
        clock: &FakeClock::at(NOON),
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
        recorded: Some(Recorded {
            run: RunKind::Poll,
            entries: &herald_flows::Entries::default(),
            missed,
            refusing: &herald_flows::RefusalCounts::default(),
        }),
    };
    let announced = pollster::block_on(announce(
        config,
        &connected,
        &ports,
        &herald_core::SourceName::new(source),
        &event(version),
        "r1",
    ));
    pollster::block_on(entries_kept(config, &ports));
    announced
}

fn days(store: &Failing) -> Vec<ActivityDay> {
    pollster::block_on(store.inner.activity_days()).unwrap()
}

fn kept(store: &Failing) -> Vec<Happening> {
    days(store)
        .into_iter()
        .flat_map(|day| day.entries)
        .map(|entry| entry.did)
        .collect()
}

fn event_of(source: &str, version: &str, routes: Vec<Routed>) -> Happening {
    Happening::Event {
        source: source.to_owned(),
        identity: format!("github.com/1/{version}"),
        kind: "release".to_owned(),
        project: "php-mutation-gate".to_owned(),
        visibility: None,
        origin: None,
        routes,
    }
}

#[test]
fn an_announced_event_is_kept_with_what_each_route_did_and_never_what_it_said() {
    let (store, missed, config) = (healthy(), Missed::default(), config(""));
    polled(&config, &store, ("gate", "v1"), &missed);
    polled(&config, &store, ("gate", "v1"), &missed);
    let days = days(&store);
    assert_eq!(days.len(), 1);
    assert_eq!(days[0].day, herald_core::utc_day(NOON));
    let routed = |outcome, steps| Routed {
        route: "releases".to_owned(),
        outcome,
        steps,
    };
    assert_eq!(
        days[0].entries,
        [
            Happened {
                at: NOON,
                run: RunKind::Poll,
                did: event_of("gate", "v1", vec![routed(Routing::Sent, 5)]),
            },
            Happened {
                at: NOON,
                run: RunKind::Poll,
                did: event_of("gate", "v1", vec![routed(Routing::Already, 0)]),
            },
        ]
    );
    let written = serde_json::to_string(&days[0]).unwrap();
    assert!(!written.contains("## Added"), "{written}");
    assert!(!written.contains("example.org"), "{written}");
    assert_eq!(missed.taken(), None);
}

#[test]
fn an_event_no_route_takes_is_kept_as_unrouted() {
    let (store, missed) = (healthy(), Missed::default());
    assert_eq!(
        polled(&config(""), &store, ("elsewhere", "v1"), &missed),
        []
    );
    assert_eq!(kept(&store), [event_of("elsewhere", "v1", Vec::new())]);
}

#[test]
fn a_private_event_is_kept_as_private() {
    let (store, missed) = (healthy(), Missed::default());
    let config = config("");
    let prepared = pollster::block_on(prepare(
        &config,
        &secrets(),
        &FakeSigner,
        herald_config::Uses::Polls,
    ))
    .unwrap();
    let connected = prepared
        .connect(|_| Ok::<_, ()>(Script::default()))
        .unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        store: &store,
        clock: &FakeClock::at(NOON),
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
        recorded: Some(Recorded {
            run: RunKind::Announce,
            entries: &herald_flows::Entries::default(),
            missed: &missed,
            refusing: &herald_flows::RefusalCounts::default(),
        }),
    };
    let private = event("v1").seen_as(Visibility::Private);
    pollster::block_on(announce(
        &config,
        &connected,
        &ports,
        &herald_core::SourceName::new("elsewhere"),
        &private,
        "r1",
    ));
    pollster::block_on(entries_kept(&config, &ports));
    let entries: Vec<Happened> = days(&store).remove(0).entries;
    assert_eq!(entries[0].run, RunKind::Announce);
    assert!(
        matches!(
            &entries[0].did,
            Happening::Event {
                visibility: Some(Visibility::Private),
                ..
            }
        ),
        "{entries:?}"
    );
    assert!(!entries[0].public());
    let origin = herald_core::Origin {
        forge: "github".to_owned(),
        host: "github.com".to_owned(),
        owner: "acme".to_owned(),
        repository: "acme/secret".to_owned(),
        id: "42".to_owned(),
        topics: vec!["internal-topic".to_owned()],
        properties: std::collections::BTreeMap::new(),
        visibility: Visibility::Private,
        areas: None,
        source: None,
    };
    pollster::block_on(announce(
        &config,
        &connected,
        &ports,
        &herald_core::SourceName::new("elsewhere"),
        &event("v2").from_origin(origin),
        "r1",
    ));
    pollster::block_on(entries_kept(&config, &ports));
    let entries: Vec<Happened> = days(&store).remove(0).entries;
    let Happening::Event { origin, .. } = &entries[1].did else {
        panic!("{entries:?}");
    };
    assert_eq!(
        origin,
        &Some(OfRepository {
            host: "github.com".to_owned(),
            repository: "acme/secret".to_owned(),
        })
    );
    let written = serde_json::to_string(&entries[1]).unwrap();
    assert!(!written.contains("internal-topic"), "{written}");
}

#[test]
fn nothing_is_kept_where_the_run_keeps_none_the_record_is_off_or_the_store_keeps_none() {
    let store = healthy();
    pollster::block_on(run(
        &config(""),
        &store,
        &FakeClock::at(NOON),
        &script(),
        "v1",
        "r1",
    ));
    assert_eq!(days(&store), []);
    let mut off = config("");
    off.retention.activity = None;
    let missed = Missed::default();
    polled(&off, &store, ("gate", "v2"), &missed);
    assert_eq!(days(&store), []);
    let unkept = Failing {
        fault: Fault::KeepsNoActivity,
        ..healthy()
    };
    polled(&config(""), &unkept, ("gate", "v1"), &missed);
    assert_eq!(days(&unkept), []);
    assert_eq!(missed.taken(), None);
}

#[test]
fn an_entry_that_cannot_be_kept_is_heard_once_and_the_announcement_stands() {
    let missed = Missed::default();
    let broken = Failing {
        fault: Fault::WritesActivity,
        ..healthy()
    };
    let announced = polled(&config(""), &broken, ("gate", "v1"), &missed);
    assert_eq!(outcome(&announced), &Outcome::Sent { steps: all() });
    assert_eq!(
        missed.taken().as_deref(),
        Some("the store could not be reached: broken")
    );
    assert_eq!(missed.taken(), None);
    let conflicting = Failing {
        fault: Fault::ActivityConflict,
        ..healthy()
    };
    polled(&config(""), &conflicting, ("gate", "v1"), &missed);
    polled(&config(""), &broken, ("gate", "v2"), &missed);
    assert_eq!(
        missed.taken().as_deref(),
        Some("the day's activity record kept changing"),
        "the first reason is kept"
    );
}

#[test]
fn a_day_keeps_as_many_entries_as_the_config_says_and_counts_the_rest() {
    let (store, missed) = (healthy(), Missed::default());
    let mut config = config("");
    config.retention.activity = Some(ActivityBounds {
        most: 1,
        ..ActivityBounds::default()
    });
    for version in ["v1", "v2", "v3"] {
        polled(&config, &store, ("gate", version), &missed);
    }
    let days = days(&store);
    assert_eq!(days[0].entries.len(), 1);
    assert_eq!(days[0].more, 2);
}

fn refusals(world: &World) -> Vec<(String, Unadmitted, u64)> {
    days(&world.store)
        .into_iter()
        .flat_map(|day| day.refused)
        .map(|refusals| (refusals.to, refusals.why, refusals.count))
        .collect()
}

/// The version of the day's record the world keeps.
fn version(world: &World) -> u64 {
    let day = herald_core::utc_day(crate::inbound::at());
    pollster::block_on(world.store.inner.activity_day(&day))
        .unwrap()
        .map_or(0, |kept| kept.version.0)
}

fn forged(world: &World) -> u16 {
    let forged = signed("guessed", EVENT.as_bytes());
    let headers = [("X-Hub-Signature-256", forged.as_str())];
    world
        .answer(&hooked("/hooks/gate", &headers, EVENT.as_bytes()))
        .reply
        .status
}

#[test]
fn a_webhook_refused_for_its_signature_or_as_a_replay_is_counted_without_what_it_carried() {
    let world = World::new(Script::default()).recording();
    assert_eq!(forged(&world), 401);
    let signature = signed("hook-secret", EVENT.as_bytes());
    let headers = [
        ("X-Hub-Signature-256", signature.as_str()),
        ("X-GitHub-Event", "release"),
    ];
    let taken = world.answer(&hooked("/hooks/gate", &headers, EVENT.as_bytes()));
    assert_eq!(taken.reply.status, 202);
    let again = world.answer(&hooked("/hooks/gate", &headers, EVENT.as_bytes()));
    assert_eq!(again.reply.status, 409);
    let gate = || "sources.gate".to_owned();
    assert_eq!(
        refusals(&world),
        [
            (gate(), Unadmitted::Unverified, 1),
            (gate(), Unadmitted::Replay, 1)
        ]
    );
    let written = serde_json::to_string(&days(&world.store)).unwrap();
    for carried in ["guessed", "sha256=", "php-mutation-gate v", "release"] {
        assert!(!written.contains(carried), "{carried}: {written}");
    }
    assert_eq!(days(&world.store)[0].entries, []);
    let Some(job @ Job::Announce { .. }) = taken.job else {
        panic!("the release is left to announce");
    };
    world.work(job);
    let entries = days(&world.store).remove(0).entries;
    let last = entries.last().unwrap();
    assert_eq!(last.run, RunKind::Server);
    assert!(
        matches!(&last.did, Happening::Event { source, .. } if source == "gate"),
        "{last:?}"
    );
}

#[test]
fn a_flood_of_refused_requests_writes_once_a_period_and_leaves_every_entry_in_place() {
    let five = jiff::SignedDuration::from_mins(5);
    for (set, every) in [(None, ActivityBounds::REFUSALS_EVERY), (Some(five), five)] {
        flooded(set, every);
    }
}

/// A flood of forged requests to a world whose record writes refusals at
/// most once each `set`, the default where `None`, written once each
/// `every`.
fn flooded(set: Option<jiff::SignedDuration>, every: jiff::SignedDuration) {
    let mut config = crate::serving::config();
    if let Some(set) = set {
        config.retention.activity = Some(ActivityBounds {
            refusals_every: set,
            ..ActivityBounds::default()
        });
    }
    let world = World::with(config, Script::default()).recording();
    let signature = signed("hook-secret", EVENT.as_bytes());
    let headers = [
        ("X-Hub-Signature-256", signature.as_str()),
        ("X-GitHub-Event", "release"),
    ];
    let taken = world.answer(&hooked("/hooks/gate", &headers, EVENT.as_bytes()));
    let Some(job) = taken.job else {
        panic!("the release is left to announce");
    };
    world.work(job);
    let entries = days(&world.store).remove(0).entries;
    assert_eq!(entries.len(), 1);
    let before = version(&world);
    for _ in 0..500 {
        assert_eq!(forged(&world), 401);
    }
    assert_eq!(version(&world), before + 1, "one write for the flood");
    let gate = || "sources.gate".to_owned();
    assert_eq!(refusals(&world), [(gate(), Unadmitted::Unverified, 1)]);
    let later = crate::inbound::at().checked_add(every).unwrap();
    world.at(later
        .checked_sub(jiff::SignedDuration::from_secs(1))
        .unwrap());
    forged(&world);
    assert_eq!(
        version(&world),
        before + 1,
        "nothing written within the period"
    );
    world.at(later);
    forged(&world);
    assert_eq!(version(&world), before + 2);
    let day = days(&world.store).remove(0);
    assert_eq!(day.refused[0].count, 502);
    assert_eq!(day.refused[0].last, later);
    assert_eq!((day.entries, day.more), (entries, 0));
}

#[test]
fn a_refusal_count_that_cannot_be_written_is_heard_and_the_request_still_refused() {
    let mut world = World::new(Script::default()).recording();
    world.store.fault = Fault::WritesActivity;
    assert_eq!(forged(&world), 401);
    assert_eq!(
        world.missed.as_ref().and_then(Missed::taken).as_deref(),
        Some("the store could not be reached: broken")
    );
}

#[test]
fn a_request_refused_for_another_reason_is_not_kept() {
    let mut world = World::new(Script::default()).recording();
    world.store.fault = Fault::Admits;
    let signature = signed("hook-secret", EVENT.as_bytes());
    let headers = [
        ("X-Hub-Signature-256", signature.as_str()),
        ("X-GitHub-Event", "release"),
    ];
    let answered = world.answer(&hooked("/hooks/gate", &headers, EVENT.as_bytes()));
    assert_eq!(answered.reply.status, 503);
    assert_eq!(refusals(&world), []);
}

#[test]
fn a_day_keeps_no_more_entries_than_a_record_of_its_store_holds() {
    let (store, missed) = (healthy(), Missed::default());
    let config = loaded(&written("").replace("kind = \"sqlite\"", "kind = \"deno-kv\""));
    let room = config.store.most_record().unwrap();
    for version in 0..400 {
        polled(
            &config,
            &store,
            ("elsewhere", &format!("v{version}")),
            &missed,
        );
    }
    let day = days(&store).remove(0);
    assert!(day.bytes() <= room, "{} of {room}", day.bytes());
    assert!(day.entries.len() > 100, "{}", day.entries.len());
    assert_eq!(day.entries.len() as u64 + day.more, 400);
    assert_eq!(missed.taken(), None);
}

/// Each of `versions`, from `source`, announced by one run at the time
/// `clock` tells, moved on by `step` after each, then the run's entries
/// written: how often the store's record was written before they were, and
/// how often in all.
fn one_run(
    (config, store): (&herald_config::Config, &Failing),
    clock: &FakeClock,
    (source, versions): (&str, &[&str]),
    step: jiff::SignedDuration,
) -> (u32, u32) {
    let prepared = pollster::block_on(prepare(
        config,
        &secrets(),
        &FakeSigner,
        herald_config::Uses::Polls,
    ))
    .unwrap();
    let connected = prepared
        .connect(|_| Ok::<_, ()>(Script::default()))
        .unwrap();
    let missed = Missed::default();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        store,
        clock,
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
        recorded: Some(Recorded {
            run: RunKind::Poll,
            entries: &herald_flows::Entries::default(),
            missed: &missed,
            refusing: &herald_flows::RefusalCounts::default(),
        }),
    };
    for version in versions {
        pollster::block_on(announce(
            config,
            &connected,
            &ports,
            &herald_core::SourceName::new(source),
            &event(version),
            "r1",
        ));
        clock.advance(step);
    }
    let before = *store.activity_writes.lock().unwrap();
    pollster::block_on(entries_kept(config, &ports));
    assert_eq!(missed.taken(), None);
    (before, *store.activity_writes.lock().unwrap())
}

#[test]
fn a_run_writes_its_day_s_record_once_however_many_events_it_announced() {
    let (store, config) = (healthy(), config(""));
    let clock = FakeClock::at(NOON);
    let versions = ["v1", "v2", "v3"];
    assert_eq!(
        one_run(
            (&config, &store),
            &clock,
            ("elsewhere", &versions),
            jiff::SignedDuration::from_secs(1)
        ),
        (0, 1)
    );
    let expected: Vec<Happening> = versions
        .iter()
        .map(|version| event_of("elsewhere", version, Vec::new()))
        .collect();
    assert_eq!(kept(&store), expected);
    assert_eq!(
        one_run(
            (&config, &store),
            &clock,
            ("elsewhere", &[]),
            jiff::SignedDuration::ZERO
        ),
        (1, 1),
        "a run that gathered nothing writes nothing"
    );
}

#[test]
fn a_run_that_crosses_midnight_keeps_each_entry_in_its_own_day() {
    let (store, config) = (healthy(), config(""));
    let before_midnight = NOON
        .checked_add(jiff::SignedDuration::from_secs(12 * 3600 - 30))
        .unwrap();
    let clock = FakeClock::at(before_midnight);
    assert_eq!(
        one_run(
            (&config, &store),
            &clock,
            ("elsewhere", &["v1", "v2"]),
            jiff::SignedDuration::from_mins(1)
        ),
        (0, 2)
    );
    let days = days(&store);
    let kept: Vec<(String, usize)> = days
        .iter()
        .map(|day| (day.day.clone(), day.entries.len()))
        .collect();
    let after_midnight = before_midnight
        .checked_add(jiff::SignedDuration::from_mins(1))
        .unwrap();
    assert_eq!(
        kept,
        [
            (herald_core::utc_day(before_midnight), 1),
            (herald_core::utc_day(after_midnight), 1)
        ]
    );
    assert_ne!(kept[0].0, kept[1].0);
}

#[test]
fn a_run_s_entries_are_bounded_one_by_one_when_its_day_is_written() {
    let store = healthy();
    let mut config = config("");
    config.retention.activity = Some(ActivityBounds {
        most: 2,
        ..ActivityBounds::default()
    });
    let missed = Missed::default();
    polled(&config, &store, ("elsewhere", "v0"), &missed);
    let clock = FakeClock::at(NOON);
    one_run(
        (&config, &store),
        &clock,
        ("elsewhere", &["v1", "v2", "v3"]),
        jiff::SignedDuration::ZERO,
    );
    let days = days(&store);
    assert_eq!((days[0].entries.len(), days[0].more), (2, 2));
}
