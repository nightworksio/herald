//! A route holds what comes in its quiet hours, each event in a record of
//! its own, and announces it as one, or each, at the first round at or
//! after they end (ADR-0096).

use herald_config::{Config, load};
use herald_core::{
    Attribute, Draft, Event, Hold, Key, Kind, RouteId, SIGNAL, Signal, SourceName, WITHDRAWN,
};
use herald_flows::{Budget, Outcome, Ports, Sweep, Swept, next_due};
use herald_ports::{Ledger, Waiting};
use herald_testing::{FakeClock, FakeSigner};

use crate::grouping::{at, body, grouped, posted, release, round_outcomes, sent, swept};
use crate::harness::*;

/// A config whose route `train` keeps the quiet hours `quiet`, with the
/// keys `extra` beside them.
fn quiet(quiet: &str, extra: &str) -> Config {
    renamed("train", quiet, extra)
}

/// [`quiet`], its route's id `id`; its quiet hours `false` where `quiet`
/// is "off", and `quiet` itself where it is a list of windows.
fn renamed(id: &str, quiet: &str, extra: &str) -> Config {
    let quiet = if quiet == "off" {
        "quiet = false".to_owned()
    } else if quiet.starts_with('[') {
        format!("quiet = {quiet}")
    } else {
        format!("quiet = {{ between = [\"12:00\", \"13:00\"]{quiet} }}")
    };
    let text = format!(
        r#"version = 1
[store]
kind = "sqlite"
[destinations.discord]
kind = "discord"
token = {{ secret = "HERALD_DISCORD_TOKEN" }}
[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"
[[routes]]
id = "{id}"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000100"
template = "train"
{quiet}
{extra}
[templates.train]
title = "{{% if group %}}{{{{ group.key }}}} of {{{{ events | length }}}}{{% else %}}{{{{ event.project }}}} alone{{% endif %}}"
body = "{{% for member in events %}}{{{{ member.project }}}} with {{{{ member.body[:20] }}}} and {{% endfor %}}"
"#
    );
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn quieted(minutes: i64) -> Outcome {
    Outcome::Quieted {
        until: at(minutes),
        told: format!("{:02}:{:02} UTC", 12 + minutes / 60, minutes % 60),
    }
}

fn held(store: &Failing, event: &Event) -> Option<herald_core::Pending> {
    let hold = Hold::Quiet {
        route: RouteId::new("train"),
        identity: event.identity().clone(),
    };
    pollster::block_on(store.inner.pending(&hold))
        .unwrap()
        .map(|kept| kept.value)
}

fn withdrawn(project: &str, id: u32) -> Event {
    let mut attributes = herald_core::versioned("v1.2.0".to_owned(), false);
    attributes.insert(
        SIGNAL.to_owned(),
        Attribute::Text(Signal::Release.name().to_owned()),
    );
    attributes.insert(WITHDRAWN.to_owned(), Attribute::Flag(true));
    Event::normalise(Draft {
        identity: format!("github.com/{id}/v1.2.0"),
        kind: Kind::RELEASE,
        project: project.to_owned(),
        attributes,
        title: format!("{project} v1.2.0"),
        body: String::new(),
        links: [("release".to_owned(), "https://example.org/r".to_owned())].into(),
        occurred: NOON,
    })
    .unwrap()
}

#[test]
fn what_comes_in_quiet_hours_is_held_then_announced_as_one_when_they_end() {
    let (config, store) = (quiet("", ""), healthy());
    let script = Script::answering(&[POSTED]);
    assert_eq!(
        sent(&config, (&store, NOON), &script, &release("cli", 2)),
        quieted(60)
    );
    assert_eq!(
        sent(&config, (&store, at(10)), &script, &release("core", 1)),
        quieted(60)
    );
    let kept = held(&store, &release("cli", 2)).unwrap();
    assert_eq!((kept.opened, kept.due), (NOON, at(60)));
    assert_eq!(kept.events.len(), 1);
    assert_eq!(
        swept(&config, (&store, at(59)), &script),
        Vec::<Swept>::new()
    );
    assert_eq!(script.seen(), Vec::<String>::new());
    let round = swept(&config, (&store, at(60)), &script);
    assert_eq!(round_outcomes(&round), [posted()]);
    assert_eq!(round[0].source, SourceName::new("gate"));
    let text = body(&script, 0);
    assert!(text.contains("quiet/github.com/2/v1.2.0 of 2"), "{text}");
    assert!(
        text.contains("cli with notes and core with notes and"),
        "{text}"
    );
    for event in [release("cli", 2), release("core", 1)] {
        assert_eq!(held(&store, &event), None);
        let key = Key::derive(&RouteId::new("train"), event.identity());
        let entry = pollster::block_on(store.inner.entry(&key))
            .unwrap()
            .unwrap()
            .value;
        assert_eq!(entry.group.as_deref(), Some("quiet/github.com/2/v1.2.0"));
    }
    assert_eq!(
        swept(&config, (&store, at(61)), &script),
        Vec::<Swept>::new()
    );
    assert_eq!(
        sent(&config, (&store, at(70)), &script, &release("cli", 2)),
        Outcome::AlreadyAnnounced
    );
}

#[test]
fn outside_quiet_hours_nothing_is_held() {
    let script = Script::answering(&[POSTED]);
    assert_eq!(
        sent(
            &quiet("", ""),
            (&healthy(), at(-1)),
            &script,
            &release("cli", 2)
        ),
        posted()
    );
}

#[test]
fn past_most_the_rest_go_in_the_next_message() {
    let (config, store) = (quiet(", most = 1", ""), healthy());
    let script = Script::answering(&[POSTED, POSTED]);
    for (minutes, event) in [(0, release("cli", 2)), (5, release("core", 1))] {
        assert_eq!(
            sent(&config, (&store, at(minutes)), &script, &event),
            quieted(60)
        );
    }
    let round = swept(&config, (&store, at(60)), &script);
    assert_eq!(round_outcomes(&round), [posted(), posted()]);
    for (index, first) in [(0, "cli"), (1, "core")] {
        let text = body(&script, index);
        assert!(
            text.contains(&format!("\"description\":\"{first} with notes and\"")),
            "{text}"
        );
        assert!(
            text.contains(&format!("quiet/github.com/{}/v1.2.0 of 1", 2 - index)),
            "{text}"
        );
    }
}

#[test]
fn each_is_announced_alone_in_the_order_it_came_where_the_route_delivers_each() {
    let (config, store) = (quiet(", deliver = \"each\"", ""), healthy());
    let script = Script::answering(&[POSTED, POSTED]);
    sent(&config, (&store, at(5)), &script, &release("core", 1));
    sent(&config, (&store, at(6)), &script, &release("cli", 2));
    let round = swept(&config, (&store, at(60)), &script);
    assert_eq!(round_outcomes(&round), [posted(), posted()]);
    let titles: Vec<String> = (0..2).map(|index| body(&script, index)).collect();
    assert!(titles[0].contains("core alone"), "{titles:?}");
    assert!(titles[1].contains("cli alone"), "{titles:?}");
    assert_eq!(held(&store, &release("core", 1)), None);
}

#[test]
fn an_event_held_again_takes_its_record_and_a_withdrawn_one_is_let_go() {
    let (config, store) = (quiet("", ""), healthy());
    let script = Script::answering(&[]);
    sent(&config, (&store, at(1)), &script, &release("cli", 2));
    let changed = crate::grouping::member("cli", 2, Signal::Release, "better notes");
    assert_eq!(
        sent(&config, (&store, at(2)), &script, &changed),
        quieted(60)
    );
    let kept = held(&store, &changed).unwrap();
    assert_eq!(kept.opened, at(1));
    assert_eq!(kept.events[0].event.body(), "better notes");
    let outcome = sent(&config, (&store, at(3)), &script, &withdrawn("cli", 2));
    assert!(
        matches!(&outcome, Outcome::Skipped(why) if why.contains("withdrawn before they ended")),
        "{outcome:?}"
    );
    assert_eq!(held(&store, &changed), None);
    assert_eq!(
        swept(&config, (&store, at(60)), &script),
        Vec::<Swept>::new()
    );
    assert_eq!(script.seen(), Vec::<String>::new());
}

#[test]
fn an_event_the_config_no_longer_routes_is_let_go_and_a_gone_route_s_records_forgotten() {
    let store = healthy();
    let script = Script::answering(&[]);
    sent(&quiet("", ""), (&store, NOON), &script, &release("cli", 2));
    let narrowed = quiet("", "match = { projects = [\"web\"] }");
    let round = swept(&narrowed, (&store, at(60)), &script);
    let [
        Swept {
            outcome:
                Sweep::Released {
                    announced,
                    withheld,
                },
            ..
        },
    ] = round.as_slice()
    else {
        panic!("{round:?}");
    };
    assert_eq!(announced, &Vec::<herald_flows::Fresh>::new());
    assert!(
        withheld
            .as_deref()
            .is_some_and(|why| why.contains("no longer lets it reach the route")),
        "{withheld:?}"
    );
    assert_eq!(held(&store, &release("cli", 2)), None);
    sent(&quiet("", ""), (&store, NOON), &script, &release("core", 1));
    let gone = renamed("other", "", "");
    assert_eq!(swept(&gone, (&store, at(60)), &script), Vec::<Swept>::new());
    assert_eq!(held(&store, &release("core", 1)), None);
    assert_eq!(script.seen(), Vec::<String>::new());
}

#[test]
fn a_group_falling_due_in_quiet_hours_waits_for_their_end() {
    let (config, store) = (
        grouped("", "quiet = { between = [\"12:20\", \"13:00\"] }"),
        healthy(),
    );
    let script = Script::answering(&[POSTED]);
    assert_eq!(
        sent(&config, (&store, NOON), &script, &release("cli", 2)),
        crate::grouping::gathered(30)
    );
    assert_eq!(
        swept(&config, (&store, at(30)), &script),
        Vec::<Swept>::new()
    );
    assert_eq!(next(&store, at(30)), Some(at(60)));
    assert_eq!(
        round_outcomes(&swept(&config, (&store, at(60)), &script)),
        [posted()]
    );
    let mut unwritten = healthy();
    sent(&config, (&unwritten, NOON), &script, &release("cli", 2));
    unwritten.fault = Fault::WritesGroups;
    let round = swept(&config, (&unwritten, at(30)), &script);
    assert!(
        matches!(
            round.as_slice(),
            [Swept {
                outcome: Sweep::Stopped(_),
                ..
            }]
        ),
        "{round:?}"
    );
    unwritten.fault = Fault::Nothing;
    assert_eq!(next(&unwritten, at(30)), None);
}

#[test]
fn a_group_an_event_released_from_quiet_hours_leads_inside_later_ones_waits_for_their_end() {
    let config = grouped(
        ", until = \"lead\"",
        "quiet = [{ between = [\"12:00\", \"12:30\"], deliver = \"each\" }, { between = [\"12:40\", \"13:00\"] }]",
    );
    let (store, script) = (healthy(), Script::answering(&[POSTED]));
    assert_eq!(
        sent(&config, (&store, NOON), &script, &release("core", 1)),
        quieted(30)
    );
    assert_eq!(
        round_outcomes(&swept(&config, (&store, at(45)), &script)),
        [crate::grouping::gathered(60)]
    );
    assert_eq!(script.seen(), Vec::<String>::new());
    assert_eq!(next(&store, at(45)), Some(at(60)));
    assert_eq!(
        round_outcomes(&swept(&config, (&store, at(60)), &script)),
        [posted()]
    );
    let unled = healthy();
    sent(&config, (&unled, NOON), &script, &release("cli", 2));
    assert_eq!(
        round_outcomes(&swept(&config, (&unled, at(45)), &script)),
        [crate::grouping::gathered(75)]
    );
    assert_eq!(next(&unled, at(45)), Some(at(75)));
}

#[test]
fn what_quiet_hours_held_stays_held_where_its_announcement_fails() {
    let (config, store) = (quiet("", ""), healthy());
    sent(
        &config,
        (&store, NOON),
        &Script::answering(&[]),
        &release("cli", 2),
    );
    let failing = Script::answering(&[("/channels/1566200000000000100/messages", 500, "")]);
    let outcomes = round_outcomes(&swept(&config, (&store, at(60)), &failing));
    assert!(
        matches!(outcomes.as_slice(), [Outcome::Stopped { landed, .. }] if landed.is_empty()),
        "{outcomes:?}"
    );
    assert!(held(&store, &release("cli", 2)).is_some());
}

#[test]
fn what_quiet_hours_held_is_released_to_their_route_alone() {
    let other = "[[routes]]\nid = \"open\"\nsources = [\"gate\"]\ndestination = \"discord\"\nchannel = \"1566200000000000100\"\ntemplate = \"train\"";
    let config = quiet(", deliver = \"each\"", other);
    let (store, script) = (healthy(), Script::answering(&[POSTED, POSTED]));
    sent(&config, (&store, NOON), &script, &release("cli", 2));
    assert_eq!(script.seen().len(), 1);
    assert_eq!(
        round_outcomes(&swept(&config, (&store, at(60)), &script)),
        [posted()]
    );
    assert_eq!(script.seen().len(), 2);
}

#[test]
fn releasing_what_is_due_announces_what_quiet_hours_held() {
    let config = quiet("", "");
    let (store, script) = (healthy(), Script::answering(&[POSTED]));
    sent(&config, (&store, NOON), &script, &release("cli", 2));
    let prepared = pollster::block_on(herald_flows::prepare(
        &config,
        &secrets(),
        &FakeSigner,
        herald_config::Uses::Announces,
    ))
    .unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store: &store,
        clock: &FakeClock::at(at(60)),
        signer: &FakeSigner,
        budget: Budget::UNBOUNDED,
    };
    let released = pollster::block_on(herald_flows::release_due(&config, &connected, &ports, "r3"));
    assert_eq!(round_outcomes(&released), [posted()]);
}

#[test]
fn what_each_of_two_quiet_windows_held_is_announced_as_one_of_its_own() {
    let config = renamed(
        "train",
        "[{ between = [\"12:00\", \"12:30\"] }, { between = [\"12:40\", \"13:00\"] }]",
        "",
    );
    let (store, script) = (healthy(), Script::answering(&[POSTED, POSTED]));
    assert_eq!(
        sent(&config, (&store, NOON), &script, &release("cli", 2)),
        quieted(30)
    );
    assert_eq!(
        sent(&config, (&store, at(45)), &script, &release("web", 3)),
        quieted(60)
    );
    assert_eq!(
        round_outcomes(&swept(&config, (&store, at(60)), &script)),
        [posted(), posted()]
    );
    assert!(
        body(&script, 0).contains("cli with"),
        "{}",
        body(&script, 0)
    );
    assert!(
        body(&script, 1).contains("web with"),
        "{}",
        body(&script, 1)
    );
}

#[test]
fn a_group_until_calm_is_due_once_no_member_came_for_its_calm() {
    let (config, store) = (grouped(", until = \"calm\"", ""), healthy());
    let script = Script::answering(&[POSTED]);
    assert_eq!(
        sent(&config, (&store, NOON), &script, &release("cli", 2)),
        crate::grouping::gathered(2)
    );
    assert_eq!(
        sent(&config, (&store, at(1)), &script, &release("web", 3)),
        crate::grouping::gathered(3)
    );
    assert_eq!(
        swept(&config, (&store, at(2)), &script),
        Vec::<Swept>::new()
    );
    assert_eq!(
        round_outcomes(&swept(&config, (&store, at(3)), &script)),
        [posted()]
    );
}

#[test]
fn the_next_due_is_the_earliest_record_due_after_now() {
    let (config, store) = (quiet("", ""), healthy());
    let script = Script::answering(&[]);
    assert_eq!(next(&store, NOON), None);
    sent(&config, (&store, NOON), &script, &release("cli", 2));
    assert_eq!(next(&store, NOON), Some(at(60)));
    assert_eq!(next(&store, at(60)), None);
}

/// When the next record `store` holds falls due after `when`.
fn next(store: &Failing, when: jiff::Timestamp) -> Option<jiff::Timestamp> {
    let ports = Ports {
        recorded: None,
        store,
        clock: &FakeClock::at(when),
        signer: &FakeSigner,
        budget: Budget::UNBOUNDED,
        streams: &herald_ports::Unstreamed,
        timer: None,
    };
    pollster::block_on(next_due(&ports))
}

fn faulty(fault: Fault) -> Failing {
    Failing { fault, ..healthy() }
}

fn stopped_by(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Stopped { reason, .. } => format!("{reason:?}"),
        other => panic!("{other:?}"),
    }
}

/// A record holding `event`, where there is one, of the owner's member
/// `member` where it names one, for quiet hours that ended an hour after
/// noon.
fn kept(store: &Failing, event: Option<Event>, member: Option<&str>) {
    let identity = event.as_ref().map_or_else(
        || herald_core::Identity::new("gone"),
        |event| event.identity().clone(),
    );
    let pending = herald_core::Pending {
        hold: Hold::Quiet {
            route: RouteId::new("train"),
            identity,
        },
        events: event
            .into_iter()
            .map(|event| herald_core::HeldEvent {
                source: SourceName::new("gate"),
                member: member.map(ToOwned::to_owned),
                event,
            })
            .collect(),
        opened: NOON,
        due: at(60),
        closed: None,
        landed: false,
    };
    pollster::block_on(store.inner.put_pending(&pending, None)).unwrap();
}

#[test]
fn a_record_that_cannot_be_read_or_written_stops_the_route() {
    let config = quiet("", "");
    let script = Script::default();
    for fault in [Fault::ReadsHeld, Fault::WritesPending] {
        let outcome = sent(&config, (&faulty(fault), NOON), &script, &release("cli", 2));
        assert!(
            stopped_by(&outcome).contains("broken"),
            "{fault:?}: {outcome:?}"
        );
    }
    let outcome = sent(
        &config,
        (&faulty(Fault::PendingConflicts), NOON),
        &script,
        &release("cli", 2),
    );
    assert_eq!(
        stopped_by(&outcome),
        "Store(\"the record holding github.com/2/v1.2.0 for quiet hours changed under each of 3 writes\")"
    );
    let outcome = sent(
        &config,
        (&faulty(Fault::KeepsNoPending), NOON),
        &script,
        &release("cli", 2),
    );
    assert!(stopped_by(&outcome).contains("held events"), "{outcome:?}");
    let mut store = healthy();
    sent(&config, (&store, NOON), &script, &release("cli", 2));
    for fault in [Fault::ReadsHeld, Fault::DropsPending] {
        store.fault = fault;
        let outcome = sent(&config, (&store, at(1)), &script, &withdrawn("cli", 2));
        assert!(
            stopped_by(&outcome).contains("broken"),
            "{fault:?}: {outcome:?}"
        );
    }
}

#[test]
fn an_edit_held_for_quiet_hours_is_still_withdrawn_as_a_post() {
    let config = quiet(", edits = \"hold\"", "");
    let store = healthy();
    let script = Script::default();
    let mut edited = herald_core::versioned("v1.2.0".to_owned(), false);
    edited.insert(
        SIGNAL.to_owned(),
        Attribute::Text(Signal::Release.name().to_owned()),
    );
    edited.insert(herald_core::EDITED.to_owned(), Attribute::Flag(true));
    let edit = Event::normalise(Draft {
        identity: "github.com/2/v1.2.0".to_owned(),
        kind: Kind::RELEASE,
        project: "cli".to_owned(),
        attributes: edited,
        title: "cli v1.2.0".to_owned(),
        body: "edited".to_owned(),
        links: [("release".to_owned(), "https://example.org/r".to_owned())].into(),
        occurred: NOON,
    })
    .unwrap();
    assert_eq!(sent(&config, (&store, NOON), &script, &edit), quieted(60));
    let outcome = sent(&config, (&store, at(1)), &script, &withdrawn("cli", 2));
    assert_eq!(
        outcome,
        Outcome::Skipped(
            "the route keeps a deleted release's post, as its withdraw = \"keep\" says".to_owned()
        )
    );
    assert_eq!(held(&store, &edit), None);
}

#[test]
fn a_record_holding_nothing_or_a_member_no_longer_listed_is_let_go() {
    let config = quiet("", "");
    let script = Script::default();
    let store = healthy();
    kept(&store, None, None);
    kept(&store, Some(release("cli", 2)), Some("7"));
    let round = swept(&config, (&store, at(60)), &script);
    let withheld: Vec<Option<String>> = round
        .iter()
        .map(|swept| match &swept.outcome {
            Sweep::Released { withheld, .. } => withheld.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        withheld,
        [Some(
            "the owner's last membership record no longer holds the member".to_owned()
        )]
    );
    assert_eq!(
        pollster::block_on(store.inner.every_pending()).unwrap(),
        Vec::new()
    );
    let store = faulty(Fault::ReadsMembers);
    kept(&store, Some(release("cli", 2)), Some("7"));
    let round = swept(&config, (&store, at(60)), &script);
    assert!(
        matches!(
            round.as_slice(),
            [Swept {
                outcome: Sweep::Stopped(_),
                ..
            }]
        ),
        "{round:?}"
    );
}

#[test]
fn a_round_that_cannot_read_record_or_drop_stops_and_announces_nothing_twice() {
    let config = quiet("", "");
    let stops = |fault, events: &[Event], deliver: &Config| {
        let script = Script::answering(&[POSTED]);
        let mut store = healthy();
        for event in events {
            sent(&config, (&store, NOON), &script, event);
        }
        store.fault = fault;
        swept(deliver, (&store, at(60)), &script)
    };
    let round = stops(Fault::Reads, &[release("cli", 2)], &config);
    assert!(
        matches!(
            round.as_slice(),
            [Swept {
                outcome: Sweep::Stopped(_),
                ..
            }]
        ),
        "{round:?}"
    );
    let round = stops(Fault::GroupedConflicts, &[release("cli", 2)], &config);
    let outcomes = crate::grouping::round_outcomes(&round);
    assert!(
        matches!(outcomes.as_slice(), [Outcome::Stopped { .. }]),
        "{outcomes:?}"
    );
    let narrowed = quiet("", "match = { projects = [\"web\"] }");
    let round = stops(Fault::DropsPending, &[release("cli", 2)], &narrowed);
    assert!(
        matches!(
            round.as_slice(),
            [Swept {
                outcome: Sweep::Stopped(_),
                ..
            }]
        ),
        "{round:?}"
    );
    let each = quiet(", deliver = \"each\"", "");
    let round = stops(Fault::DropsPending, &[release("cli", 2)], &each);
    assert!(
        matches!(
            round.as_slice(),
            [Swept {
                outcome: Sweep::Stopped(_),
                ..
            }]
        ),
        "{round:?}"
    );
    let script = Script::answering(&[POSTED]);
    let mut store = healthy();
    sent(&config, (&store, NOON), &script, &release("cli", 2));
    store.fault = Fault::DropsPending;
    let outcomes = crate::grouping::round_outcomes(&swept(&config, (&store, at(60)), &script));
    assert!(
        matches!(outcomes.as_slice(), [Outcome::Stopped { landed, .. }] if !landed.is_empty()),
        "{outcomes:?}"
    );
    store.fault = Fault::Nothing;
    let again = swept(&config, (&store, at(61)), &script);
    assert_eq!(again, Vec::<Swept>::new());
    assert_eq!(script.seen().len(), 1);
}

#[test]
fn a_route_that_keeps_quiet_hours_no_longer_announces_what_they_held_at_once() {
    let store = healthy();
    let script = Script::answering(&[POSTED]);
    sent(&quiet("", ""), (&store, NOON), &script, &release("cli", 2));
    let round = swept(&renamed("train", "off", ""), (&store, at(1)), &script);
    assert_eq!(round_outcomes(&round), [posted()]);
    assert!(
        body(&script, 0).contains("cli alone"),
        "{}",
        body(&script, 0)
    );
    assert_eq!(held(&store, &release("cli", 2)), None);
}

#[test]
fn an_event_the_store_s_record_cannot_hold_is_announced_at_once() {
    let mut config = quiet("", "");
    let deno = load(
        "herald.toml",
        "version = 1\n[store]\nkind = \"deno-kv\"\n",
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap();
    config.store = deno.store;
    let store = healthy();
    let script = Script::answering(&[POSTED]);
    let long = crate::grouping::member("long", 4, Signal::Release, &"n".repeat(70_000));
    assert_eq!(sent(&config, (&store, NOON), &script, &long), posted());
    assert_eq!(
        sent(&config, (&store, NOON), &script, &release("cli", 2)),
        quieted(60)
    );
}
