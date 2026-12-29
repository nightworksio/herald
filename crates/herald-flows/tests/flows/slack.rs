use std::collections::BTreeMap;

use herald_config::{Config, Uses, load};
use herald_core::{
    Attribute, Chore, DestinationName, Draft, Event, Identity, Key, Kind, Marker, RouteId,
    Schedule, SourceName, Step, Subscription,
};
use herald_flows::{Chored, Outcome, Ports, Stop, Wire, announce, prepare, preview, wired};
use herald_kinds::Reached;
use herald_ports::{Markers as _, Schedules, Subscriptions};
use herald_testing::{FakeClock, FakeMacs, FakeSecrets};

use crate::harness::*;

const BOT: &str = r#"token = { secret = "HERALD_SLACK_TOKEN" }"#;
const HOOK: &str = r#"webhook = { secret = "HERALD_SLACK_WEBHOOK" }"#;

fn slack(credential: &str, route: &str) -> Config {
    let text = format!(
        r#"version = 1
[store]
kind = "sqlite"
[destinations.team]
kind = "slack"
{credential}
[sources.gate]
kind = "github"
repository = "o/r"
[[routes]]
id = "slacked"
sources = ["gate"]
destination = "team"
template = "t"
{route}
[templates.t]
title = "{{{{ event.title }}}}"
body = "{{{{ event.body }}}}"
"#
    );
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn secrets() -> FakeSecrets {
    FakeSecrets::default()
        .with("HERALD_SLACK_TOKEN", "xoxb-t0ken")
        .with(
            "HERALD_SLACK_WEBHOOK",
            "https://hooks.slack.com/services/T/B/x",
        )
}

const PAGING: &str = r#"version = 1
[store]
kind = "sqlite"
[destinations.team]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }
[kinds.incident]
description = "An incident."
attributes = { on_call = { type = "text" } }
[apps.console]
projects = ["euclid"]
[people.ada]
chat = { team = "U0ADA00000" }
[[routes]]
id = "paged"
sources = ["console"]
destination = "team"
template = "t"
channel = "C0123456789"
private = true
kinds = ["incident"]
mentions = { people = "on_call" }
[templates.t]
title = "{{ event.title }}"
body = "{{ event.body }}"
"#;

fn incident(id: u8, on_call: Option<&str>) -> Event {
    Event::normalise(Draft {
        identity: format!("app/console/{id}"),
        kind: Kind::new("incident").unwrap(),
        project: "euclid".to_owned(),
        title: "Down".to_owned(),
        body: "The API answers nothing.".to_owned(),
        links: BTreeMap::new(),
        attributes: on_call
            .map(|name| ("on_call".to_owned(), Attribute::Text(name.to_owned())))
            .into_iter()
            .collect(),
        occurred: NOON,
    })
    .unwrap()
}

fn posting() -> Script {
    Script::answering(&[
        (
            "/api/chat.postMessage",
            200,
            r#"{"ok":true,"channel":"C0123456789","ts":"1793448000.000100"}"#,
        ),
        (
            "/api/chat.getPermalink?channel=C0123456789&message_ts=1793448000.000100",
            200,
            r#"{"ok":true,"permalink":"https://team.slack.com/archives/C0123456789/p1793448000000100"}"#,
        ),
    ])
}

fn announced(config: &Config, store: &Failing, script: &Script) -> Outcome {
    announced_from(
        config,
        store,
        script,
        &SourceName::new("gate"),
        &event("v1"),
    )
}

fn announced_from(
    config: &Config,
    store: &Failing,
    script: &Script,
    source: &SourceName,
    event: &Event,
) -> Outcome {
    let prepared = pollster::block_on(prepare(config, &secrets(), &FakeMacs, Uses::Polls)).unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store,
        clock: &FakeClock::at(NOON),
        signer: &FakeMacs,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    let announced = pollster::block_on(announce(config, &connected, &ports, source, event, "r1"));
    outcome(&announced).clone()
}

#[test]
fn a_slack_bot_mentions_the_subscribers_herald_keeps_and_records_its_permalink() {
    let store = healthy();
    let subscription = Subscription {
        destination: DestinationName::new("team"),
        project: "php-mutation-gate".to_owned(),
        subscriber: "U0123ABCD".to_owned(),
        inbox: None,
        pending: None,
    };
    pollster::block_on(store.subscribe(&subscription)).unwrap();
    let script = posting();
    let config = slack(
        BOT,
        "channel = \"C0123456789\"\nmentions = { subscribers = true }",
    );
    assert_eq!(
        announced(&config, &store, &script),
        Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    assert_eq!(
        script.seen()[0],
        "POST https://slack.com/api/chat.postMessage"
    );
    let content: serde_json::Value = serde_json::from_slice(&script.bodies()[0]).unwrap();
    assert!(
        content["text"]
            .as_str()
            .unwrap()
            .ends_with("\n\n<@U0123ABCD>"),
        "{content}"
    );
    assert_eq!(content["channel"], "C0123456789");
}

#[test]
fn a_slack_bot_mentions_the_person_an_event_names_and_stops_at_an_event_naming_none() {
    let config = load(
        "herald.toml",
        PAGING,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let (store, script) = (healthy(), posting());
    let console = SourceName::new("console");
    assert_eq!(
        announced_from(
            &config,
            &store,
            &script,
            &console,
            &incident(1, Some("ada"))
        ),
        Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    let content: serde_json::Value = serde_json::from_slice(&script.bodies()[0]).unwrap();
    assert!(
        content["text"].as_str().unwrap().contains("<@U0ADA00000>"),
        "{content}"
    );
    let Outcome::Stopped { reason, .. } =
        announced_from(&config, &store, &script, &console, &incident(2, None))
    else {
        panic!("an event naming no one stops");
    };
    assert_eq!(
        reason,
        Stop::Template(
            "the event names no person in its attribute \"on_call\", which the route mentions one by; give it"
                .to_owned()
        )
    );
    assert_eq!(script.seen().len(), 2);
}

#[test]
fn a_slack_webhook_posts_where_it_was_made() {
    let store = healthy();
    let script = Script::answering(&[("[REDACTED:HERALD_SLACK_WEBHOOK]", 200, "ok")]);
    assert_eq!(
        announced(&slack(HOOK, ""), &store, &script),
        Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    assert_eq!(script.seen(), ["POST [REDACTED:HERALD_SLACK_WEBHOOK]"]);
}

#[test]
fn a_slack_route_keeps_no_thread_chores_and_its_channel_lists_no_threads() {
    let config = slack(BOT, "channel = \"C0123456789\"");
    let store = healthy();
    let thread = Schedule {
        key: Key::derive(&RouteId::new("slacked"), &Identity::new("1")),
        route: RouteId::new("slacked"),
        thread: "1".to_owned(),
        chore: Chore::Archive,
        due: NOON,
    };
    pollster::block_on(store.put_schedules(&[thread], &[])).unwrap();
    let script = Script::default();
    let prepared =
        pollster::block_on(prepare(&config, &secrets(), &FakeMacs, Uses::Polls)).unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let kept = housekept(&connected, &store, &herald_core::Retention::default())
        .unwrap()
        .kept;
    assert_eq!(
        kept[0].outcome,
        Chored::Dropped("Slack cannot archive or lock a thread".to_owned())
    );
    assert_eq!(script.seen(), Vec::<String>::new());
    let reached = Reached::new(herald_dest_slack::Slack::new(
        herald_dest_slack::Credential::Bot(lunarlight_secret::Secret::named(
            "HERALD_SLACK_TOKEN",
            "xoxb-t0ken",
        )),
        herald_dest_slack::RouteOptions {
            channel: Some("C0123456789".to_owned()),
            subscribe: None,
        },
        None,
    ));
    assert_eq!(
        reached.base(),
        herald_ports::Base::At("https://slack.com/api")
    );
    assert_eq!(reached.profile(), herald_dest_slack::profile(true));
    let listed = pollster::block_on(reached.read(&script).threads(&Marker::of(&[1]))).unwrap();
    assert_eq!(listed, []);
    let key = Key::derive(&RouteId::new("slacked"), &Identity::new("1"));
    let read = pollster::block_on(reached.read(&script).entry(&key, &Marker::of(&[1])));
    let Err(herald_ports::MarkersError::Unreadable { reason }) = read else {
        panic!("{read:?}");
    };
    assert!(reason.contains(herald_testing::UNSCRIPTED), "{reason}");
}

#[test]
fn a_preview_of_a_slack_webhook_posts_to_a_stand_in_for_its_url_shown_by_its_name() {
    let config = slack(HOOK, "");
    let shown = event("v1");
    let announcement = preview(&config, &shown, None).remove(0).rendered.unwrap();
    let route = config.routes[0].route.id.clone();
    let Wire::Sent(steps) = pollster::block_on(wired(&config, &route, (&announcement, &shown)))
    else {
        panic!("the route sends nothing");
    };
    let urls: Vec<(String, String)> = steps
        .iter()
        .flat_map(|stepped| &stepped.requests)
        .map(|request| (request.url.redacted(), request.url.expose().to_string()))
        .collect();
    assert_eq!(
        urls,
        [(
            "[REDACTED:HERALD_SLACK_WEBHOOK]".to_owned(),
            "https://webhook.invalid/webhook".to_owned()
        )]
    );
}
