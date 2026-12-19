use herald_config::{Config, Uses};
use herald_core::{Event, Identity, Key, RouteId, SourceName};
use herald_flows::{Outcome, Ports, announce, prepare};
use herald_ports::Ledger;
use herald_testing::{FakeClock, FakeSigner};
use jiff::{SignedDuration, Timestamp};

use crate::harness::*;

const DAY: SignedDuration = SignedDuration::from_hours(24);

fn later(days: i32) -> Timestamp {
    NOON.checked_add(DAY * days).unwrap()
}

fn announced_at(store: &Failing, script: &Script, event: &Event, days: i32) -> Outcome {
    announced_under(&config(""), store, script, event, days)
}

fn announced_under(
    config: &Config,
    store: &Failing,
    script: &Script,
    event: &Event,
    days: i32,
) -> Outcome {
    let prepared =
        pollster::block_on(prepare(config, &secrets(), &FakeSigner, Uses::Polls)).unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let clock = FakeClock::at(later(days));
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store,
        clock: &clock,
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    let mut announced = pollster::block_on(announce(
        config,
        &connected,
        &ports,
        &SourceName::new("gate"),
        event,
        "r1",
    ));
    announced.remove(0).outcome
}

fn found(store: &Failing, version: &str) -> Option<Timestamp> {
    let key = Key::derive(
        &RouteId::new("releases"),
        &Identity::new(format!("github.com/1/{version}")),
    );
    pollster::block_on(store.entry(&key))
        .unwrap()
        .unwrap()
        .value
        .found
}

#[test]
fn an_announced_item_told_by_identity_alone_is_marked_found_again_once_each_half_keep() {
    let store = healthy();
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]);
    let tag = event("v1");
    assert_eq!(
        announced_at(&store, &script, &tag, 0),
        Outcome::Sent { steps: all() }
    );
    assert_eq!(
        announced_at(&store, &script, &tag, 44),
        Outcome::AlreadyAnnounced
    );
    assert_eq!(found(&store, "v1"), None);
    assert_eq!(
        announced_at(&store, &script, &tag, 46),
        Outcome::AlreadyAnnounced
    );
    assert_eq!(found(&store, "v1"), Some(later(46)));
    assert_eq!(
        announced_at(&store, &script, &tag, 80),
        Outcome::AlreadyAnnounced
    );
    assert_eq!(found(&store, "v1"), Some(later(46)));
    let expired =
        pollster::block_on(store.expire_entries(later(120).checked_sub(DAY * 90).unwrap()))
            .unwrap();
    assert_eq!(expired, Vec::<Key>::new());
}

#[test]
fn an_announced_item_of_a_fixed_time_is_never_marked_found_and_expires_with_its_claim() {
    let store = healthy();
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]);
    let release = event("v1").at_fixed_time();
    assert_eq!(
        announced_at(&store, &script, &release, 0),
        Outcome::Sent { steps: all() }
    );
    assert_eq!(
        announced_at(&store, &script, &release, 60),
        Outcome::AlreadyAnnounced
    );
    assert_eq!(found(&store, "v1"), None);
    let expired =
        pollster::block_on(store.expire_entries(later(120).checked_sub(DAY * 90).unwrap()))
            .unwrap();
    assert_eq!(expired.len(), 1);
}

#[test]
fn a_ledger_kept_for_ever_marks_nothing_found_again() {
    let store = healthy();
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]);
    let tag = event("v1");
    let forever = loaded(&written("").replace(
        "kind = \"sqlite\"",
        "kind = \"sqlite\"\nkeep_ledger = \"forever\"",
    ));
    assert_eq!(
        announced_under(&forever, &store, &script, &tag, 0),
        Outcome::Sent { steps: all() }
    );
    assert_eq!(
        announced_under(&forever, &store, &script, &tag, 400),
        Outcome::AlreadyAnnounced
    );
    assert_eq!(found(&store, "v1"), None);
}

#[test]
fn a_find_the_store_cannot_write_stops_the_route() {
    let store = healthy();
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]);
    let tag = event("v1");
    assert_eq!(
        announced_at(&store, &script, &tag, 0),
        Outcome::Sent { steps: all() }
    );
    let refusing = Failing {
        fault: Fault::Releases,
        ..store
    };
    assert!(matches!(
        announced_at(&refusing, &script, &tag, 46),
        Outcome::Stopped { .. }
    ));
    assert_eq!(found(&refusing, "v1"), None);
}
