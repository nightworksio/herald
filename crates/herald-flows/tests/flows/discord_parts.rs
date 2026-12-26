//! A post to Discord stopped between its messages is taken up where it
//! stopped, whatever number of messages the run that began it planned.

use herald_config::{Config, load};
use herald_core::{Signal, Step};
use herald_flows::Outcome;
use serde_json::Value;

use crate::harness::*;
use crate::revise::{landed, signalled};
use crate::teams_mentions::announced_of;
use crate::teams_parts::unplan;

fn discord() -> Config {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.chat]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }
[sources.gate]
kind = "github"
repository = "o/r"
[[routes]]
id = "embedded"
sources = ["gate"]
destination = "chat"
template = "t"
channel = "1566200000000000100"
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

/// Three paragraphs, each of which fills a message of its own.
fn body() -> String {
    format!(
        "{}\n\n{}\n\n{}",
        "a".repeat(4_000),
        "b".repeat(1_900),
        "c".repeat(1_900)
    )
}

/// Where each request of `script` posts or edits a message, and the letter
/// its text is made of.
fn posted(script: &Script) -> Vec<(String, String)> {
    script
        .seen()
        .into_iter()
        .zip(script.bodies())
        .filter_map(|(line, body)| {
            let body: Value = serde_json::from_slice(&body).ok()?;
            let text = [&body["embeds"][0]["description"], &body["content"]]
                .into_iter()
                .find_map(Value::as_str)?;
            let place = line.rsplit_once("/messages")?.1.to_owned();
            Some((place, text.chars().take(1).collect()))
        })
        .collect()
}

fn sent(calls: &[(&str, &str)]) -> Vec<(String, String)> {
    calls
        .iter()
        .map(|(place, letter)| ((*place).to_owned(), (*letter).to_owned()))
        .collect()
}

const FIRST: (&str, u16, &str) = ("", 200, r#"{"id":"1"}"#);
const SECOND: (&str, u16, &str) = ("", 200, r#"{"id":"2"}"#);
const THIRD: (&str, u16, &str) = ("", 200, r#"{"id":"3"}"#);
const FORBIDDEN: (&str, u16, &str) = ("/messages", 403, "");
/// The channel read back before a message is sent again, holding the post's
/// first message and none after it.
const READ: (&str, u16, &str) = (
    "/messages?limit=100",
    200,
    r#"[{"id":"1","type":0,"author":{"id":"99"}}]"#,
);

#[test]
fn a_post_begun_as_fewer_messages_posts_each_it_did_not_and_none_again() {
    let (config, store) = (discord(), healthy());
    let release = signalled(Signal::Release, &body(), false);
    assert!(matches!(
        announced_of(&config, &store, &Script::answering(&[FIRST, FORBIDDEN]), &release),
        Outcome::Stopped { landed, remaining, .. }
            if landed == [Step::Post] && remaining == [Step::Chunk(1), Step::Chunk(2)]
    ));
    unplan(&store, "embedded", &Step::Chunk(2));
    let resuming = Script::answering(&[WHO, READ, SECOND, THIRD]);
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
    let (config, store) = (discord(), healthy());
    let tag = signalled(Signal::Tag, "", false);
    let release = signalled(Signal::Release, &body(), false);
    announced_of(&config, &store, &Script::answering(&[FIRST]), &tag);
    let stopping = Script::answering(&[("/messages/1", 403, "")]);
    assert!(matches!(
        announced_of(&config, &store, &stopping, &release),
        Outcome::Stopped { remaining, .. }
            if matches!(remaining[..], [Step::Edit { part: 0, .. }, Step::Chunk(1), Step::Chunk(2)])
    ));
    unplan(&store, "embedded", &Step::Chunk(2));
    let resuming = Script::answering(&[FIRST, SECOND, THIRD]);
    assert_eq!(
        landed(&announced_of(&config, &store, &resuming, &release)),
        ["edit 0", "Chunk(1)", "Chunk(2)"]
    );
    assert_eq!(
        posted(&resuming),
        sent(&[("/1", "a"), ("", "b"), ("", "c")])
    );
    assert_eq!(
        announced_of(&config, &store, &Script::default(), &release),
        Outcome::AlreadyAnnounced
    );
}
