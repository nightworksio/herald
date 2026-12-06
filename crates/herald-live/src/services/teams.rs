//! Microsoft Teams: an announcement by the bot, its further parts replies
//! in its thread, edited and withdrawn; and one by a Workflows webhook. Each
//! is read back through Microsoft Graph as the bot's app, which reads the
//! team's channel messages by resource-specific consent.

use std::cell::Cell;

use serde_json::Value;

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::{self, Action, Stamp, announce, marker, notes};
use crate::herald::{Given, Herald, Place};
use crate::http::{Api, Body};
use crate::wait::{SETTLE, eventually};

/// The bot's Microsoft App ID, the client id of its single-tenant app
/// registration.
pub(crate) const APP_ID: &str = "HERALD_LIVE_TEAMS_APP_ID";
/// The app registration's client secret.
pub(crate) const APP_PASSWORD: &str = "HERALD_LIVE_TEAMS_APP_PASSWORD";
/// The Microsoft Entra tenant the app is registered in and the team is of,
/// by its id.
pub(crate) const TENANT: &str = "HERALD_LIVE_TEAMS_TENANT";
/// The team the bot's app is installed in, by its group id.
pub(crate) const TEAM: &str = "HERALD_LIVE_TEAMS_TEAM";
/// The team's channel the checks post in, by its id, such as
/// `19:…@thread.tacv2`.
pub(crate) const CHANNEL: &str = "HERALD_LIVE_TEAMS_CHANNEL";
/// The URL of a workflow, triggered by "When a Teams webhook request is
/// received" by anyone, that posts to [`CHANNEL`].
pub(crate) const WEBHOOK: &str = "HERALD_LIVE_TEAMS_WEBHOOK";

const LOGIN: &str = "https://login.microsoftonline.com";
const GRAPH: &str = "https://graph.microsoft.com/v1.0";
const GRAPH_SCOPE: &str = "https://graph.microsoft.com/.default";
/// How many paragraphs the notes hold: more than the bot's 10000
/// characters a message, so the rest are replies in the post's thread.
const PARAGRAPHS: usize = 80;
/// How many of the channel's newest messages are read back, Graph's most a
/// page.
const READ: &str = "50";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "teams::a_bot_announcement_replies_in_its_thread_and_is_edited_and_withdrawn",
        needs: &[APP_ID, APP_PASSWORD, TENANT, TEAM, CHANNEL],
        run: by_bot,
    },
    Check {
        name: "teams::a_workflows_webhook_posts_an_announcement",
        needs: &[WEBHOOK, APP_ID, APP_PASSWORD, TENANT, TEAM, CHANNEL],
        run: by_webhook,
    },
];

/// The channel's messages through Graph, as the bot's app.
struct Channel {
    api: Api,
    path: String,
}

impl Channel {
    fn of(env: &Env) -> Result<(Self, Secret), Failure> {
        let password = env.secret(APP_PASSWORD)?;
        let tenant = env.var(TENANT)?;
        let token = Api::new(LOGIN)?
            .send(
                "POST",
                &format!("/{tenant}/oauth2/v2.0/token"),
                &[],
                Body::Form(&[
                    ("grant_type", "client_credentials"),
                    ("client_id", env.var(APP_ID)?),
                    ("client_secret", password.expose()),
                    ("scope", GRAPH_SCOPE),
                ]),
            )?
            .ok()?
            .json()?;
        let token = token
            .pointer("/access_token")
            .and_then(Value::as_str)
            .ok_or_else(|| Failure::new("Microsoft Entra answered no access token"))?;
        Ok((
            Self {
                api: Api::new(GRAPH)?.bearer(token)?,
                path: format!(
                    "/teams/{}/channels/{}/messages",
                    env.var(TEAM)?,
                    env.var(CHANNEL)?
                ),
            },
            password,
        ))
    }

    /// The newest message of the channel holding `word`, once it is posted.
    fn posted(&self, word: &str) -> Result<Value, Failure> {
        eventually(SETTLE, &format!("a message holding {word}"), || {
            let listed = self.api.get(&self.path, &[("$top", READ)])?.ok()?.json()?;
            Ok(listed
                .pointer("/value")
                .and_then(Value::as_array)
                .and_then(|messages| {
                    messages
                        .iter()
                        .find(|message| message.to_string().contains(word))
                        .cloned()
                }))
        })
    }

    /// The message `id`, deleted ones too, as Graph keeps them.
    fn message(&self, id: &str) -> Result<Value, Failure> {
        self.api
            .get(&format!("{}/{id}", self.path), &[])?
            .ok()?
            .json()
    }

    /// The replies in the thread of the message `id`.
    fn replies(&self, id: &str) -> Result<Vec<Value>, Failure> {
        let listed = self
            .api
            .get(&format!("{}/{id}/replies", self.path), &[("$top", READ)])?
            .ok()?
            .json()?;
        Ok(listed
            .pointer("/value")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }
}

fn id(message: &Value) -> Result<String, Failure> {
    message
        .pointer("/id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| Failure::new("Graph answered a message with no id"))
}

fn deleted(message: &Value) -> bool {
    message
        .pointer("/deletedDateTime")
        .is_some_and(|when| !when.is_null())
}

/// A config posting through the destination keys `destination` on the
/// route `route`, with the route's own keys `extra`.
fn config(destination: &str, route: &str, extra: &str) -> String {
    events::config(
        &events::records(),
        &format!("kind = \"teams\"\n{destination}"),
        route,
        extra,
    )
}

fn by_bot(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (channel, password) = Channel::of(env)?;
    let stamp = Stamp::new();
    let word = stamp.word();
    let destination = format!(
        "app_id = \"{}\"\napp_password = {{ secret = \"{APP_PASSWORD}\" }}\ntenant = \"{}\"\n",
        env.var(APP_ID)?,
        env.var(TENANT)?
    );
    let extra = format!(
        "conversation = \"{}\"\nthreads = true\nedits = \"release\"\nwithdraw = \"delete\"\n",
        env.var(CHANNEL)?
    );
    let place = Place::new(&config(&destination, &word, &extra))?;
    let marker = marker(&stamp);
    let given = [Given::secret(&password), Given::secret(&marker)];
    announce(
        &herald,
        &place,
        (&stamp, Action::Published, &notes("First", PARAGRAPHS)),
        &given,
    )?;
    let done = Cell::new(false);
    let withdrawn = || -> Result<(), Failure> {
        if done.get() {
            return Ok(());
        }
        announce(&herald, &place, (&stamp, Action::Deleted, ""), &given)?;
        done.set(true);
        Ok(())
    };
    let checked = (|| {
        let post = id(&channel.posted(&word)?)?;
        let last = format!("First {} word", PARAGRAPHS - 1);
        eventually(SETTLE, "the notes' last paragraph in the thread", || {
            Ok(channel
                .replies(&post)?
                .iter()
                .any(|reply| reply.to_string().contains(&last))
                .then_some(()))
        })?;
        announce(
            &herald,
            &place,
            (&stamp, Action::Edited, &notes("Edited", 3)),
            &given,
        )?;
        eventually(SETTLE, "the edited notes in the post", || {
            Ok(channel
                .message(&post)?
                .to_string()
                .contains("Edited 0 word")
                .then_some(()))
        })?;
        withdrawn()?;
        eventually(SETTLE, "the post and its replies deleted", || {
            let gone =
                deleted(&channel.message(&post)?) && channel.replies(&post)?.iter().all(deleted);
            Ok(gone.then_some(()))
        })
    })();
    cleaned(checked, withdrawn)
}

fn by_webhook(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (channel, _) = Channel::of(env)?;
    let webhook = env.secret(WEBHOOK)?;
    let stamp = Stamp::new();
    let word = stamp.word();
    let place = Place::new(&config(
        &format!("webhook = {{ secret = \"{WEBHOOK}\" }}\n"),
        &word,
        "",
    ))?;
    let marker = marker(&stamp);
    announce(
        &herald,
        &place,
        (&stamp, Action::Published, &notes("Line", 1)),
        &[Given::secret(&webhook), Given::secret(&marker)],
    )?;
    let posted = channel.posted(&word)?;
    ensure(posted.to_string().contains("Line 0 word"), || {
        format!("the webhook's post of {word} does not hold the notes")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_message_is_deleted_where_graph_names_when() {
        assert!(deleted(
            &json!({ "deletedDateTime": "2026-12-05T00:00:00Z" })
        ));
        assert!(!deleted(&json!({ "deletedDateTime": null })));
        assert!(!deleted(&json!({})));
    }
}
