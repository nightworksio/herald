//! Slack: a test message by `herald doctor --online --post`, and an
//! announcement threaded, pinned, edited and withdrawn, each read back
//! through Slack's Web API as the bot.

use serde_json::{Value, json};

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::{self, Action, Stamp, announce, marker, notes};
use crate::herald::{Given, Herald, Place};
use crate::http::{Api, Body};
use crate::wait::{SETTLE, eventually};

/// A bot token (`xoxb-`) with chat:write, users:read, channels:history (or
/// groups:history for a private channel), pins:read and pins:write.
pub(crate) const TOKEN: &str = "HERALD_LIVE_SLACK_TOKEN";
/// The channel the checks post in, by id, which the bot has joined.
pub(crate) const CHANNEL: &str = "HERALD_LIVE_SLACK_CHANNEL";

const API: &str = "https://slack.com/api";
/// How many paragraphs the notes hold: more than one message takes, so the
/// rest go to the thread.
const PARAGRAPHS: usize = 40;

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "slack::doctor_posts_a_test_message",
        needs: &[TOKEN, CHANNEL],
        run: doctor_posts,
    },
    Check {
        name: "slack::an_announcement_is_threaded_pinned_edited_and_withdrawn",
        needs: &[TOKEN, CHANNEL],
        run: announcement,
    },
];

/// Slack's Web API, as the bot, in the checks' channel.
struct Bot {
    api: Api,
    channel: String,
}

impl Bot {
    fn of(env: &Env) -> Result<(Self, Secret), Failure> {
        let token = env.secret(TOKEN)?;
        Ok((
            Self {
                api: Api::new(API)?.bearer(token.expose())?,
                channel: env.var(CHANNEL)?.to_owned(),
            },
            token,
        ))
    }

    /// The Web API method `method` read with `query`, where Slack says ok.
    fn read(&self, method: &str, query: &[(&str, &str)]) -> Result<Value, Failure> {
        said(
            method,
            self.api.get(&format!("/{method}"), query)?.ok()?.json()?,
        )
    }

    /// The channel's messages since `stamp`, newest first.
    fn since(&self, stamp: &Stamp) -> Result<Vec<Value>, Failure> {
        let oldest = seconds(stamp.millis());
        let read = self.read(
            "conversations.history",
            &[
                ("channel", &self.channel),
                ("oldest", &oldest),
                ("limit", "100"),
            ],
        )?;
        Ok(read
            .pointer("/messages")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// The first message since `stamp` whose text holds `word`, once it is
    /// posted.
    fn posted(&self, stamp: &Stamp, word: &str) -> Result<Value, Failure> {
        eventually(SETTLE, &format!("a message holding {word}"), || {
            Ok(self
                .since(stamp)?
                .into_iter()
                .find(|message| text(message).contains(word)))
        })
    }

    /// The message `ts` and its thread's replies, oldest first; none where
    /// it is gone.
    fn thread(&self, ts: &str) -> Result<Vec<Value>, Failure> {
        let answer = self
            .api
            .get(
                "/conversations.replies",
                &[("channel", &self.channel), ("ts", ts)],
            )?
            .ok()?
            .json()?;
        if answer.pointer("/error").and_then(Value::as_str) == Some("thread_not_found") {
            return Ok(Vec::new());
        }
        let answer = said("conversations.replies", answer)?;
        Ok(answer
            .pointer("/messages")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// Whether the message `ts` is pinned in the channel.
    fn pinned(&self, ts: &str) -> Result<bool, Failure> {
        let read = self.read("pins.list", &[("channel", &self.channel)])?;
        Ok(read
            .pointer("/items")
            .and_then(Value::as_array)
            .is_some_and(|items| {
                items
                    .iter()
                    .any(|item| item.pointer("/message/ts").and_then(Value::as_str) == Some(ts))
            }))
    }

    /// The bot's message `ts` deleted; one already gone is no failure.
    fn delete(&self, ts: &str) -> Result<(), Failure> {
        let answer = self
            .api
            .send(
                "POST",
                "/chat.delete",
                &[],
                Body::Json(&json!({ "channel": self.channel, "ts": ts })),
            )?
            .ok()?
            .json()?;
        if answer.pointer("/error").and_then(Value::as_str) == Some("message_not_found") {
            return Ok(());
        }
        said("chat.delete", answer).map(|_| ())
    }
}

/// `answer`, where Slack says it is ok.
fn said(method: &str, answer: Value) -> Result<Value, Failure> {
    if answer.pointer("/ok").and_then(Value::as_bool) == Some(true) {
        return Ok(answer);
    }
    Err(Failure::new(format!(
        "Slack's {method} said {}",
        answer
            .pointer("/error")
            .and_then(Value::as_str)
            .unwrap_or("nothing")
    )))
}

/// A Slack timestamp of `millis` since the Unix epoch.
fn seconds(millis: u64) -> String {
    format!("{}.{:03}000", millis / 1000, millis % 1000)
}

fn text(message: &Value) -> &str {
    message
        .pointer("/text")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn ts(message: &Value) -> Result<String, Failure> {
    message
        .pointer("/ts")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| Failure::new("Slack answered a message with no ts"))
}

/// A config posting to the channel on the route `route`, with the route's
/// own keys `extra`.
fn config(route: &str, channel: &str, extra: &str) -> String {
    events::config(
        &events::records(),
        &format!("kind = \"slack\"\ntoken = {{ secret = \"{TOKEN}\" }}\n"),
        route,
        &format!("channel = \"{channel}\"\n{extra}"),
    )
}

fn doctor_posts(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (bot, token) = Bot::of(env)?;
    let stamp = Stamp::new();
    let route = stamp.word();
    let place = Place::new(&config(&route, &bot.channel, ""))?;
    let marker = marker(&stamp);
    herald
        .run(
            &place,
            &["doctor", "--online", "--post"],
            &[Given::secret(&token), Given::secret(&marker)],
        )?
        .succeeded("doctor --online --post")?;
    let posted = bot.posted(&stamp, &route)?;
    bot.delete(&ts(&posted)?)
}

fn announcement(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (bot, token) = Bot::of(env)?;
    let stamp = Stamp::new();
    let word = stamp.word();
    let extra = "thread = { name = \"{{ event.title }}\" }\npin = true\nedits = \"release\"\nwithdraw = \"delete\"\n";
    let place = Place::new(&config(&word, &bot.channel, extra))?;
    let marker = marker(&stamp);
    let given = [Given::secret(&token), Given::secret(&marker)];
    announce(
        &herald,
        &place,
        (&stamp, Action::Published, &notes("First", PARAGRAPHS)),
        &given,
    )?;
    let post = ts(&bot.posted(&stamp, &word)?)?;
    let checked = (|| {
        ensure(
            text(&bot.posted(&stamp, &word)?).contains("First 0 word"),
            || format!("the post {post} does not open with the notes' first paragraph"),
        )?;
        ensure(bot.pinned(&post)?, || {
            format!("the post {post} is not pinned")
        })?;
        let last = format!("First {} word", PARAGRAPHS - 1);
        eventually(SETTLE, "the notes' last paragraph in the thread", || {
            Ok(bot
                .thread(&post)?
                .iter()
                .skip(1)
                .any(|reply| text(reply).contains(&last))
                .then_some(()))
        })?;
        announce(
            &herald,
            &place,
            (&stamp, Action::Edited, &notes("Edited", 3)),
            &given,
        )?;
        eventually(SETTLE, "the edited notes in the post", || {
            Ok(bot
                .since(&stamp)?
                .iter()
                .any(|message| {
                    ts(message).ok().as_deref() == Some(post.as_str())
                        && text(message).contains("Edited 0 word")
                })
                .then_some(()))
        })?;
        announce(&herald, &place, (&stamp, Action::Deleted, ""), &given)?;
        let left = bot.thread(&post)?;
        ensure(
            left.iter().all(|message| {
                message.pointer("/subtype").and_then(Value::as_str) == Some("tombstone")
            }),
            || {
                format!(
                    "the post {post} or its thread is still there after the release was deleted: {} messages",
                    left.len()
                )
            },
        )
    })();
    cleaned(checked, || {
        for message in bot.thread(&post)? {
            bot.delete(&ts(&message)?)?;
        }
        bot.delete(&post)
    })
}
