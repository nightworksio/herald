//! Matrix: a test message by `herald doctor --online --post`, and an
//! announcement threaded, pinned, edited and withdrawn, each read back
//! through the homeserver's client-server API as the bot account.

use serde_json::{Value, json};

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::{self, Action, Stamp, announce, marker, notes};
use crate::herald::{Given, Herald, Place};
use crate::http::{Api, Body};
use crate::wait::{SETTLE, eventually};

/// The homeserver's base URL, such as `https://matrix.org`.
pub(crate) const HOMESERVER: &str = "HERALD_LIVE_MATRIX_HOMESERVER";
/// The bot account's access token.
pub(crate) const TOKEN: &str = "HERALD_LIVE_MATRIX_TOKEN";
/// The room the checks post in, by its id, which the bot has joined with
/// the power to pin and redact.
pub(crate) const ROOM: &str = "HERALD_LIVE_MATRIX_ROOM";

/// How many paragraphs the notes hold: more than herald's 16 KiB a message,
/// so the rest go to the thread.
const PARAGRAPHS: usize = 80;
/// How many of the room's newest events are read back.
const READ: &str = "100";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "matrix::doctor_posts_a_test_message",
        needs: &[HOMESERVER, TOKEN, ROOM],
        run: doctor_posts,
    },
    Check {
        name: "matrix::an_announcement_is_threaded_pinned_edited_and_withdrawn",
        needs: &[HOMESERVER, TOKEN, ROOM],
        run: announcement,
    },
];

/// The client-server API, as the bot, in the checks' room.
struct Bot {
    api: Api,
    room: String,
}

impl Bot {
    fn of(env: &Env) -> Result<(Self, Secret), Failure> {
        let token = env.secret(TOKEN)?;
        let base = format!(
            "{}/_matrix/client",
            env.var(HOMESERVER)?.trim_end_matches('/')
        );
        Ok((
            Self {
                api: Api::new(&base)?.bearer(token.expose())?,
                room: url::form_urlencoded::byte_serialize(env.var(ROOM)?.as_bytes()).collect(),
            },
            token,
        ))
    }

    /// The room's newest events, newest first.
    fn newest(&self) -> Result<Vec<Value>, Failure> {
        let read = self
            .api
            .get(
                &format!("/v3/rooms/{}/messages", self.room),
                &[("dir", "b"), ("limit", READ)],
            )?
            .ok()?
            .json()?;
        Ok(read
            .pointer("/chunk")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// The newest message holding `word`, once it is posted.
    fn posted(&self, word: &str) -> Result<Value, Failure> {
        eventually(SETTLE, &format!("a message holding {word}"), || {
            Ok(self
                .newest()?
                .into_iter()
                .find(|event| body(event).contains(word) && relation(event).is_none()))
        })
    }

    /// The event `id`, as the homeserver serves it now.
    fn event(&self, id: &str) -> Result<Value, Failure> {
        self.api
            .get(
                &format!("/v3/rooms/{}/event/{}", self.room, encoded(id)),
                &[],
            )?
            .ok()?
            .json()
    }

    /// The events of the thread `root`.
    fn thread(&self, root: &str) -> Result<Vec<Value>, Failure> {
        let read = self
            .api
            .get(
                &format!(
                    "/v1/rooms/{}/relations/{}/m.thread",
                    self.room,
                    encoded(root)
                ),
                &[],
            )?
            .ok()?
            .json()?;
        Ok(read
            .pointer("/chunk")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// Whether `id` is among the room's pinned events.
    fn pinned(&self, id: &str) -> Result<bool, Failure> {
        let answer = self.api.get(
            &format!("/v3/rooms/{}/state/m.room.pinned_events", self.room),
            &[],
        )?;
        if answer.status == 404 {
            return Ok(false);
        }
        let state = answer.ok()?.json()?;
        Ok(state
            .pointer("/pinned")
            .and_then(Value::as_array)
            .is_some_and(|pinned| pinned.iter().any(|pin| pin.as_str() == Some(id))))
    }

    /// The event `id` redacted.
    fn redact(&self, id: &str, transaction: &str) -> Result<(), Failure> {
        self.api
            .send(
                "PUT",
                &format!(
                    "/v3/rooms/{}/redact/{}/{transaction}",
                    self.room,
                    encoded(id)
                ),
                &[],
                Body::Json(&json!({ "reason": "a herald live check cleaning up" })),
            )?
            .ok()
            .map(|_| ())
    }
}

fn encoded(id: &str) -> String {
    url::form_urlencoded::byte_serialize(id.as_bytes()).collect()
}

fn body(event: &Value) -> &str {
    event
        .pointer("/content/body")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn relation(event: &Value) -> Option<&str> {
    event
        .pointer("/content/m.relates_to/rel_type")
        .and_then(Value::as_str)
}

fn id(event: &Value) -> Result<String, Failure> {
    event
        .pointer("/event_id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| Failure::new("the homeserver answered an event with no id"))
}

fn config(env: &Env, route: &str, extra: &str) -> Result<String, Failure> {
    Ok(events::config(
        &events::records(),
        &format!(
            "kind = \"matrix\"\nhomeserver = \"{}\"\ntoken = {{ secret = \"{TOKEN}\" }}\n",
            env.var(HOMESERVER)?
        ),
        route,
        &format!("room = \"{}\"\n{extra}", env.var(ROOM)?),
    ))
}

fn doctor_posts(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (bot, token) = Bot::of(env)?;
    let stamp = Stamp::new();
    let route = stamp.word();
    let place = Place::new(&config(env, &route, "")?)?;
    let marker = marker(&stamp);
    herald
        .run(
            &place,
            &["doctor", "--online", "--post"],
            &[Given::secret(&token), Given::secret(&marker)],
        )?
        .succeeded("doctor --online --post")?;
    let posted = id(&bot.posted(&route)?)?;
    bot.redact(&posted, &format!("{route}-doctor"))
}

fn announcement(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (bot, token) = Bot::of(env)?;
    let stamp = Stamp::new();
    let word = stamp.word();
    let extra = "thread = { name = \"{{ event.title }}\" }\npin = true\nedits = \"release\"\nwithdraw = \"delete\"\n";
    let place = Place::new(&config(env, &word, extra)?)?;
    let marker = marker(&stamp);
    let given = [Given::secret(&token), Given::secret(&marker)];
    announce(
        &herald,
        &place,
        (&stamp, Action::Published, &notes("First", PARAGRAPHS)),
        &given,
    )?;
    let post = id(&bot.posted(&word)?)?;
    let checked = (|| {
        ensure(body(&bot.event(&post)?).contains("First 0 word"), || {
            format!("the post {post} does not open with the notes' first paragraph")
        })?;
        ensure(bot.pinned(&post)?, || {
            format!("the post {post} is not pinned")
        })?;
        let last = format!("First {} word", PARAGRAPHS - 1);
        eventually(SETTLE, "the notes' last paragraph in the thread", || {
            Ok(bot
                .thread(&post)?
                .iter()
                .any(|event| body(event).contains(&last))
                .then_some(()))
        })?;
        announce(
            &herald,
            &place,
            (&stamp, Action::Edited, &notes("Edited", 3)),
            &given,
        )?;
        eventually(SETTLE, "the edit of the post", || {
            Ok(bot
                .newest()?
                .iter()
                .any(|event| {
                    relation(event) == Some("m.replace")
                        && event
                            .pointer("/content/m.relates_to/event_id")
                            .and_then(Value::as_str)
                            == Some(post.as_str())
                        && event
                            .pointer("/content/m.new_content/body")
                            .and_then(Value::as_str)
                            .is_some_and(|text| text.contains("Edited 0 word"))
                })
                .then_some(()))
        })?;
        announce(&herald, &place, (&stamp, Action::Deleted, ""), &given)?;
        let withdrawn = bot.event(&post)?;
        ensure(withdrawn.pointer("/content/body").is_none(), || {
            format!("the post {post} is not redacted after the release was deleted")
        })
    })();
    cleaned(checked, || {
        let mut events = bot.thread(&post)?;
        events.push(bot.event(&post)?);
        for (index, event) in events.iter().enumerate() {
            if event.pointer("/content/body").is_some() {
                bot.redact(&id(event)?, &format!("{word}-{index}"))?;
            }
        }
        Ok(())
    })
}
