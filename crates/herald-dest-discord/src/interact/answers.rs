//! herald's answers to an interaction: the responses an endpoint gives, and
//! the requests that answer through the interaction's webhook.

use herald_core::AnswerButton;
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use serde_json::{Map, Value, json};

use super::{Interacting, Replying};
use crate::request::{ACTION_ROW, BUTTON_STYLE_PRIMARY, COMPONENT_BUTTON, json, path};

/// The answer to a ping.
const PONG: u64 = 1;
/// An answer that says herald is working, to be edited once it has worked.
const DEFERRED: u64 = 5;
/// An answer listing the completions of what a member typed.
const CHOICES: u64 = 8;
/// The flag of a message the asker alone sees.
const EPHEMERAL: u64 = 64;
/// The longest message Discord takes, in characters.
pub const MESSAGE: usize = 2_000;

impl Interacting {
    fn callback(&self, replying: &Replying, body: String) -> Option<Request> {
        let path = path(&["interactions", &replying.id]).ok()?;
        let url = SecretText::plain(format!("{}{path}/", self.api))
            .and_secret(replying.token.clone())
            .and("/callback");
        Some(json(Method::Post, url, None, body))
    }

    fn hook(&self, replying: &Replying, rest: &str) -> Option<SecretText> {
        let path = path(&["webhooks", &self.interactions.application]).ok()?;
        Some(
            SecretText::plain(format!("{}{path}/", self.api))
                .and_secret(replying.token.clone())
                .and(rest),
        )
    }

    /// The request that answers the interaction `replying` names as one that
    /// is being worked, seen by the asker alone unless `public`: the answer
    /// an endpoint gives in its response, sent where the gateway carried the
    /// interaction.
    #[must_use]
    pub(crate) fn defer(&self, replying: &Replying, public: bool) -> Option<Request> {
        self.callback(replying, deferred(public))
    }

    /// The request that answers the interaction `replying` names with
    /// `projects` as the completions of what was typed, sent where the
    /// gateway carried the interaction; none where its id names nothing.
    #[must_use]
    pub fn complete(&self, replying: &Replying, projects: &[String]) -> Option<Request> {
        self.callback(replying, choices(projects))
    }

    /// The requests that answer the interaction `replying` names with
    /// `parts`, each within [`MESSAGE`]: the first in place of the answer
    /// that said herald was working, each other as a follow-up, seen by the
    /// asker alone unless `public`. No answer mentions anyone.
    #[must_use]
    pub fn answered(&self, replying: &Replying, parts: &[String], public: bool) -> Vec<Request> {
        self.answer_requests(replying, parts, public, None)
    }

    /// The requests that answer the press `replying` names with `parts`,
    /// as [`Interacting::answered`] does for the presser alone, the first
    /// carrying `button`.
    #[must_use]
    pub fn answered_with(
        &self,
        replying: &Replying,
        parts: &[String],
        button: &AnswerButton,
    ) -> Vec<Request> {
        self.answer_requests(replying, parts, false, Some(button))
    }

    fn answer_requests(
        &self,
        replying: &Replying,
        parts: &[String],
        public: bool,
        button: Option<&AnswerButton>,
    ) -> Vec<Request> {
        let flags = if public { 0 } else { EPHEMERAL };
        let components = button.map(|button| {
            json!([{
                "type": ACTION_ROW,
                "components": [{
                    "type": COMPONENT_BUTTON,
                    "style": BUTTON_STYLE_PRIMARY,
                    "label": button.label,
                    "custom_id": button.id,
                }],
            }])
        });
        parts
            .iter()
            .enumerate()
            .filter_map(|(index, part)| {
                let (method, rest, body) = if index == 0 {
                    let mut body = Map::new();
                    body.insert("content".to_owned(), json!(part));
                    body.insert("allowed_mentions".to_owned(), json!({ "parse": [] }));
                    if let Some(components) = &components {
                        body.insert("components".to_owned(), components.clone());
                    }
                    (Method::Patch, "/messages/@original", Value::Object(body))
                } else {
                    (
                        Method::Post,
                        "",
                        json!({
                            "content": part,
                            "flags": flags,
                            "allowed_mentions": { "parse": [] },
                        }),
                    )
                };
                let hook = self.hook(replying, rest)?;
                Some(json(method, hook, None, body.to_string()))
            })
            .collect()
    }
}

/// The response that answers a ping.
#[must_use]
pub(crate) fn pong() -> String {
    json!({ "type": PONG }).to_string()
}

/// The response that says herald is working on an interaction, seen by the
/// asker alone unless `public`.
#[must_use]
pub fn deferred(public: bool) -> String {
    if public {
        json!({ "type": DEFERRED }).to_string()
    } else {
        json!({ "type": DEFERRED, "data": { "flags": EPHEMERAL } }).to_string()
    }
}

/// The response that lists `projects` as the completions of what a member
/// typed.
#[must_use]
pub fn choices(projects: &[String]) -> String {
    let choices: Vec<Value> = projects
        .iter()
        .map(|project| json!({ "name": project, "value": project }))
        .collect();
    json!({ "type": CHOICES, "data": { "choices": choices } }).to_string()
}
