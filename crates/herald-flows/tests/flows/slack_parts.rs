//! A post to Slack stopped part-way is taken up where it stopped: a message
//! whose answer was lost is read back by its marks and not sent again, and
//! each message the run that began it did not plan is sent.

use herald_config::{Config, Uses, load};
use herald_core::{Event, Signal, SourceName, Step};
use herald_flows::{Outcome, Ports, Stop, announce, prepare};
use herald_testing::{FakeClock, FakeMacs, FakeSecrets};
use serde_json::{Value, json};

use crate::harness::*;
use crate::revise::{landed, signalled};
use crate::teams_parts::unplan;

fn slack() -> Config {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.team]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }
[sources.gate]
kind = "github"
repository = "o/r"
[[routes]]
id = "slacked"
sources = ["gate"]
destination = "team"
template = "t"
channel = "C0123456789"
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
    let secrets = FakeSecrets::default().with("HERALD_SLACK_TOKEN", "xoxb-t0ken");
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

/// Three paragraphs, each of which fills a message of its own.
fn body() -> String {
    let filler = |letter: &str| letter.repeat(2_900);
    format!("{}\n\n{}\n\n{}", filler("a"), filler("b"), filler("c"))
}

/// The message each request of `script` that says one edits, none where it
/// posts one, and the letter its text is made of.
fn posted(script: &Script) -> Vec<(String, String)> {
    script
        .bodies()
        .into_iter()
        .filter_map(|body| {
            let content: Value = serde_json::from_slice(&body).ok()?;
            let text = content["text"].as_str()?;
            let letter = ["a", "b", "c"]
                .into_iter()
                .find(|letter| text.contains(&letter.repeat(100)))?;
            let edited = content["ts"].as_str().unwrap_or_default();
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

const FIRST: (&str, u16, &str) = ("", 200, r#"{"ok":true,"ts":"1.1"}"#);
const SECOND: (&str, u16, &str) = ("", 200, r#"{"ok":true,"ts":"1.2"}"#);
const THIRD: (&str, u16, &str) = ("", 200, r#"{"ok":true,"ts":"1.3"}"#);
const FAILED: (&str, u16, &str) = ("", 200, r#"{"ok":false,"error":"internal_error"}"#);
const REFUSED: (&str, u16, &str) = ("", 200, r#"{"ok":false,"error":"not_in_channel"}"#);
const LINK: (&str, u16, &str) = (
    "/chat.getPermalink?channel=C0123456789&message_ts=1.1",
    200,
    r#"{"ok":true,"permalink":"https://team.slack.com/archives/C0123456789/p11"}"#,
);
const BOT: (&str, u16, &str) = ("/auth.test", 200, r#"{"ok":true,"bot_id":"B01"}"#);
const APP: (&str, u16, &str) = (
    "/bots.info?bot=B01",
    200,
    r#"{"ok":true,"bot":{"id":"B01","app_id":"A01"}}"#,
);
const HISTORY: &str =
    "/conversations.history?channel=C0123456789&limit=100&include_all_metadata=true";
const REPLIES: &str =
    "/conversations.replies?channel=C0123456789&ts=1.1&limit=100&include_all_metadata=true";

/// The channel read back before a message is sent again, holding the post's
/// first message, which `posted` sent, as Slack gives it back.
fn channel(posted: &Script) -> String {
    let mut message: Value = serde_json::from_slice(&posted.bodies()[0]).unwrap();
    let members = message.as_object_mut().unwrap();
    members.remove("channel");
    members.extend([
        ("ts".to_owned(), json!("1.1")),
        ("bot_id".to_owned(), json!("B01")),
        ("app_id".to_owned(), json!("A01")),
    ]);
    json!({ "ok": true, "messages": [message] }).to_string()
}

#[test]
fn a_post_slack_made_and_failed_to_answer_is_found_by_its_marks_and_never_made_twice() {
    let (config, store) = (slack(), healthy());
    let release = signalled(Signal::Release, "One line.", false);
    let failing = Script::answering(&[FAILED]);
    assert!(matches!(
        announced_of(&config, &store, &failing, &release),
        Outcome::Stopped { reason: Stop::RetryAfter(_), remaining, .. }
            if remaining == [Step::Post]
    ));
    let channel = channel(&failing);
    let read = |line| (line, 200, channel.as_str());
    let retrying = Script::answering(&[BOT, APP, read(HISTORY), read(REPLIES)]);
    assert_eq!(
        announced_of(&config, &store, &retrying, &release),
        Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    assert_eq!(retrying.seen().len(), 4);
    assert!(
        retrying
            .seen()
            .iter()
            .all(|asked| asked.starts_with("GET ")),
        "{:?}",
        retrying.seen()
    );
    assert_eq!(
        announced_of(&config, &store, &Script::default(), &release),
        Outcome::AlreadyAnnounced
    );
}

#[test]
fn a_post_slack_failed_to_make_is_made_once_the_channel_shows_none() {
    let (config, store) = (slack(), healthy());
    let release = signalled(Signal::Release, "One line.", false);
    announced_of(&config, &store, &Script::answering(&[FAILED]), &release);
    let none = (HISTORY, 200, r#"{"ok":true,"messages":[]}"#);
    let retrying = Script::answering(&[BOT, APP, none, FIRST, LINK]);
    assert_eq!(
        announced_of(&config, &store, &retrying, &release),
        Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    assert_eq!(
        announced_of(&config, &store, &Script::default(), &release),
        Outcome::AlreadyAnnounced
    );
}

#[test]
fn a_post_begun_as_fewer_messages_posts_each_it_did_not_and_none_again() {
    let (config, store) = (slack(), healthy());
    let release = signalled(Signal::Release, &body(), false);
    let stopping = Script::answering(&[FIRST, LINK, FAILED]);
    assert!(matches!(
        announced_of(&config, &store, &stopping, &release),
        Outcome::Stopped { landed, remaining, .. }
            if landed == [Step::Post] && remaining == [Step::Chunk(1), Step::Chunk(2)]
    ));
    unplan(&store, "slacked", &Step::Chunk(2));
    let channel = channel(&stopping);
    let read = |line| (line, 200, channel.as_str());
    let resuming = Script::answering(&[BOT, APP, read(HISTORY), read(REPLIES), SECOND, THIRD]);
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
    let (config, store) = (slack(), healthy());
    let tag = signalled(Signal::Tag, "", false);
    let release = signalled(Signal::Release, &body(), false);
    announced_of(&config, &store, &Script::answering(&[FIRST, LINK]), &tag);
    assert!(matches!(
        announced_of(&config, &store, &Script::answering(&[REFUSED]), &release),
        Outcome::Stopped { remaining, .. }
            if matches!(remaining[..], [Step::Edit { part: 0, .. }, Step::Chunk(1), Step::Chunk(2)])
    ));
    unplan(&store, "slacked", &Step::Chunk(2));
    let resuming = Script::answering(&[FIRST, SECOND, THIRD]);
    assert_eq!(
        landed(&announced_of(&config, &store, &resuming, &release)),
        ["edit 0", "Chunk(1)", "Chunk(2)"]
    );
    assert_eq!(
        posted(&resuming),
        sent(&[("1.1", "a"), ("", "b"), ("", "c")])
    );
    assert_eq!(
        announced_of(&config, &store, &Script::default(), &release),
        Outcome::AlreadyAnnounced
    );
}
