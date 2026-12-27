//! A post to Matrix stopped between its messages is taken up where it
//! stopped, whatever number of messages the run that began it planned.

use herald_config::{Config, Uses, load};
use herald_core::{Event, Signal, SourceName, Step};
use herald_flows::{Outcome, Ports, announce, prepare};
use herald_testing::{FakeClock, FakeMacs, FakeSecrets};
use serde_json::Value;

use crate::harness::*;
use crate::revise::{landed, signalled};
use crate::teams_parts::unplan;

fn matrix() -> Config {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.room]
kind = "matrix"
homeserver = "https://matrix.example"
token = { secret = "HERALD_MATRIX_TOKEN" }
[sources.gate]
kind = "github"
repository = "o/r"
[[routes]]
id = "roomed"
sources = ["gate"]
destination = "room"
template = "t"
room = "!releases:matrix.example"
[templates.t]
title = "{{ event.title }}"
body = "{{ event.body }}"
"#;
    load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn announced_of(config: &Config, store: &Failing, script: &Script, event: &Event) -> Outcome {
    let secrets = FakeSecrets::default().with("HERALD_MATRIX_TOKEN", "t0ken");
    let prepared = pollster::block_on(prepare(config, &secrets, &FakeMacs, Uses::Polls)).unwrap();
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
    let announced = pollster::block_on(announce(
        config,
        &connected,
        &ports,
        &SourceName::new("gate"),
        event,
        "r1",
    ));
    outcome(&announced).clone()
}

/// Three paragraphs, each of which fills a message of its own: a message
/// holds its text twice, as its body and its HTML.
fn body() -> String {
    let filler = |letter: &str| letter.repeat(8_000);
    format!("{}\n\n{}\n\n{}", filler("a"), filler("b"), filler("c"))
}

/// The event each request of `script` edits, none where it posts a message,
/// and the letter its text is made of.
fn posted(script: &Script) -> Vec<(String, String)> {
    script
        .bodies()
        .into_iter()
        .filter_map(|body| {
            let content: Value = serde_json::from_slice(&body).ok()?;
            let text = content["m.new_content"]["body"]
                .as_str()
                .or_else(|| content["body"].as_str())?;
            let letter = ["a", "b", "c"]
                .into_iter()
                .find(|letter| text.contains(&letter.repeat(100)))?;
            let edited = match &content["m.relates_to"]["rel_type"] {
                Value::String(relation) if relation == "m.replace" => {
                    content["m.relates_to"]["event_id"].as_str()?
                }
                _ => "",
            };
            Some((edited.to_owned(), letter.to_owned()))
        })
        .collect()
}

fn sent(calls: &[(&str, &str)]) -> Vec<(String, String)> {
    calls
        .iter()
        .map(|(edited, letter)| ((*edited).to_owned(), (*letter).to_owned()))
        .collect()
}

const FIRST: (&str, u16, &str) = ("", 200, r#"{"event_id":"$1"}"#);
const SECOND: (&str, u16, &str) = ("", 200, r#"{"event_id":"$2"}"#);
const THIRD: (&str, u16, &str) = ("", 200, r#"{"event_id":"$3"}"#);
const FORBIDDEN: (&str, u16, &str) = ("", 403, r#"{"errcode":"M_FORBIDDEN","error":"no"}"#);
const WHOAMI: (&str, u16, &str) = (
    "/account/whoami",
    200,
    r#"{"user_id":"@herald:matrix.example"}"#,
);
/// The room's pins, of which there are none yet.
const NO_PINS: (&str, u16, &str) = (
    "/state/m.room.pinned_events",
    404,
    r#"{"errcode":"M_NOT_FOUND"}"#,
);

/// The room read back before a message is sent again, holding the post's
/// first message, which carries the marks `posted` wrote, and none after
/// it.
fn timeline(posted: &Script) -> String {
    let content: Value = serde_json::from_slice(&posted.bodies()[0]).unwrap();
    serde_json::json!({ "chunk": [{
        "event_id": "$1",
        "sender": "@herald:matrix.example",
        "type": "m.room.message",
        "origin_server_ts": 1,
        "content": content,
    }] })
    .to_string()
}

#[test]
fn a_post_begun_as_fewer_messages_posts_each_it_did_not_and_none_again() {
    let (config, store) = (matrix(), healthy());
    let release = signalled(Signal::Release, &body(), false);
    let stopping = Script::answering(&[FIRST, FORBIDDEN]);
    assert!(matches!(
        announced_of(&config, &store, &stopping, &release),
        Outcome::Stopped { landed, remaining, .. }
            if landed == [Step::Post] && remaining == [Step::Chunk(1), Step::Chunk(2)]
    ));
    unplan(&store, "roomed", &Step::Chunk(2));
    let timeline = timeline(&stopping);
    let read = ("/messages?dir=b&limit=15", 200, timeline.as_str());
    let resuming = Script::answering(&[WHOAMI, read, NO_PINS, SECOND, THIRD]);
    assert_eq!(
        announced_of(&config, &store, &resuming, &release),
        Outcome::Sent {
            steps: vec![Step::Chunk(1), Step::Chunk(2)]
        }
    );
    assert_eq!(posted(&resuming), sent(&[("", "b"), ("", "c")]));
    assert_eq!(
        announced_of(&config, &store, &Script::default(), &release),
        Outcome::AlreadyAnnounced
    );
}

#[test]
fn an_edit_begun_as_fewer_messages_shows_every_part_of_the_revision_once() {
    let (config, store) = (matrix(), healthy());
    let tag = signalled(Signal::Tag, "", false);
    let release = signalled(Signal::Release, &body(), false);
    announced_of(&config, &store, &Script::answering(&[FIRST]), &tag);
    assert!(matches!(
        announced_of(&config, &store, &Script::answering(&[FORBIDDEN]), &release),
        Outcome::Stopped { remaining, .. }
            if matches!(remaining[..], [Step::Edit { part: 0, .. }, Step::Chunk(1), Step::Chunk(2)])
    ));
    unplan(&store, "roomed", &Step::Chunk(2));
    let resuming = Script::answering(&[FIRST, SECOND, THIRD]);
    assert_eq!(
        landed(&announced_of(&config, &store, &resuming, &release)),
        ["edit 0", "Chunk(1)", "Chunk(2)"]
    );
    assert_eq!(
        posted(&resuming),
        sent(&[("$1", "a"), ("", "b"), ("", "c")])
    );
    assert_eq!(
        announced_of(&config, &store, &Script::default(), &release),
        Outcome::AlreadyAnnounced
    );
}
