//! Slack's commands: what a member asked, read from a slash command or a
//! button press, and herald's answers as the requests Slack takes
//! (ADR-0016).

use std::collections::BTreeMap;
use std::fmt;

use herald_core::itself::USER_AGENT;
use herald_core::{
    Acts, AnswerButton, Answering, Asked, Command, DestinationName, Doing, OfferButton, Phrase,
    Place, Pressed, SecretRef, Stage, Worded, Wording, worded,
};
use herald_ports::Answered as _;
use lunarlight_http::form::{Form, Limits};
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde_json::{Map, Value, json};

use crate::domain::Domain;
use crate::interactions::DEFAULT_NAME;
use crate::interactions::{Interactions, Via};
use crate::read::quoted;
use crate::slack::SLACK;
use crate::web_api;

/// The action id of the button that subscribes to a project.
pub const SUBSCRIBE: &str = "herald_subscribe";
/// The most characters a section block's text holds.
pub(crate) const SECTION: usize = 3_000;
/// The most blocks a message holds.
const BLOCKS: usize = 50;

/// How a Slack destination takes and answers commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interacting {
    api: String,
    hooks: String,
    given: Option<String>,
    domain: Domain,
    interactions: Interactions,
    signing: Option<Secret<String>>,
    app: Option<Secret<String>>,
    enterprise: Option<String>,
    team: Option<String>,
}

/// Where herald's answer to a command goes: the command's response URL,
/// open for thirty minutes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replying {
    /// The response URL, which carries its own token.
    pub url: Secret<String>,
}

/// What a request Slack sent asks of herald.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    /// A command or a button press, to answer once it is worked.
    Asked {
        /// What was asked.
        asked: Box<Asked>,
        /// Where the answer goes.
        replying: Replying,
    },
    /// A press of a button that acts, to answer once it is worked
    /// (ADR-0098).
    Pressed {
        /// The press.
        pressed: Box<Pressed>,
        /// Where the answer goes.
        replying: Replying,
    },
    /// A command herald cannot read, answered at once with how to give one.
    Usage,
    /// Something herald does not answer, such as another app's button.
    Ignored,
}

/// Why a request could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreadCommand {
    /// The body is neither a slash command nor a button press.
    NotACommand,
    /// It names no channel, no member or no response URL, or a response URL
    /// that is not Slack's.
    Unplaced,
}

impl fmt::Display for UnreadCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotACommand => "the body is neither a Slack command nor a button press",
            Self::Unplaced => {
                "the request names no channel, member or Slack response URL of its own"
            }
        })
    }
}

impl Interacting {
    /// How the destination with `interactions` takes commands, at `api` or
    /// Slack's own API, its response URLs on Slack's hooks or, where `api`
    /// is another base, on it.
    #[must_use]
    pub fn new(interactions: Interactions, api: Option<&str>) -> Self {
        Self {
            api: String::new(),
            hooks: String::new(),
            given: api.map(|api| api.trim_end_matches('/').to_owned()),
            domain: Domain::default(),
            interactions,
            signing: None,
            app: None,
            enterprise: None,
            team: None,
        }
        .on(Domain::default())
    }

    /// How it takes commands on the Slack `domain` names: its API, response
    /// URLs and sessions there, where no `api` was given.
    #[must_use]
    pub fn on(self, domain: Domain) -> Self {
        Self {
            api: self.given.clone().unwrap_or_else(|| domain.api()),
            hooks: self.given.clone().unwrap_or_else(|| domain.hooks()),
            domain,
            ..self
        }
    }

    /// How it takes presses in the Enterprise Grid organization
    /// `enterprise` names, where it names one, for its workspace `team`:
    /// bound to the organization, and to `team` where a press names the
    /// workspace the app is installed on.
    #[must_use]
    pub fn in_enterprise(self, enterprise: Option<&str>, team: Option<&str>) -> Self {
        Self {
            enterprise: enterprise.map(str::to_owned),
            team: team.map(str::to_owned),
            ..self
        }
    }

    /// How it takes commands, with the signing secret requests are checked
    /// against and the app-level token Socket Mode is opened with.
    #[must_use]
    pub fn keyed(self, signing: Option<Secret<String>>, app: Option<Secret<String>>) -> Self {
        Self {
            signing,
            app,
            ..self
        }
    }

    /// The signing secret requests are checked against, where it is set.
    #[must_use]
    pub(crate) fn signing_secret(&self) -> Option<&Secret<String>> {
        self.signing.as_ref()
    }

    /// The app-level token Socket Mode is opened with, where it is set.
    #[must_use]
    pub(crate) fn app_token(&self) -> Option<&Secret<String>> {
        self.app.as_ref()
    }

    /// The base URL of the API it opens Socket Mode connections at.
    #[must_use]
    pub fn api(&self) -> &str {
        &self.api
    }

    /// The base URL its answers are posted to.
    #[must_use]
    pub fn hooks(&self) -> &str {
        &self.hooks
    }

    /// How it carries commands.
    #[must_use]
    pub fn via(&self) -> Via {
        self.interactions.via
    }

    /// The domains its sessions may connect under.
    #[must_use]
    pub fn session_domains(&self) -> Vec<&str> {
        self.interactions.session_domains(self.domain)
    }

    /// The secret holding the signing secret each request posted to herald
    /// is checked against.
    #[must_use]
    pub fn signing(&self) -> Option<&SecretRef> {
        self.interactions.signing.as_ref()
    }

    /// The secret holding the app-level token Socket Mode is opened with.
    #[must_use]
    pub fn app(&self) -> Option<&SecretRef> {
        self.interactions.app.as_ref()
    }

    /// How it answers, whatever carries the commands.
    #[must_use]
    pub fn answering(&self) -> Answering {
        self.interactions.answering()
    }

    /// What the request `body`, posted to `destination` as a form, asks: a
    /// slash command, or a button press carried in its `payload`.
    ///
    /// # Errors
    ///
    /// When it is neither, or names no channel, member or response URL of
    /// Slack's.
    pub fn received(
        &self,
        destination: &DestinationName,
        body: &[u8],
    ) -> Result<Received, UnreadCommand> {
        let form = Form::read(body, Limits::new()).map_err(|_| UnreadCommand::NotACommand)?;
        let fields: BTreeMap<String, String> = form
            .fields()
            .map(|(name, value)| (name.to_owned(), value.expose().clone()))
            .collect();
        if fields.get("ssl_check").map(String::as_str) == Some("1") {
            return Ok(Received::Ignored);
        }
        if let Some(payload) = fields.get("payload") {
            let payload: Value =
                serde_json::from_str(payload).map_err(|_| UnreadCommand::NotACommand)?;
            return self.pressed(destination, &payload);
        }
        self.command(destination, &fields)
    }

    /// What the slash command with `fields` asks, as Slack posts it or
    /// carries it over Socket Mode.
    ///
    /// # Errors
    ///
    /// As [`Interacting::received`].
    pub fn command(
        &self,
        destination: &DestinationName,
        fields: &BTreeMap<String, String>,
    ) -> Result<Received, UnreadCommand> {
        let field = |name: &str| fields.get(name).map(String::as_str);
        let given = field("command").ok_or(UnreadCommand::NotACommand)?;
        if given != self.interactions.command {
            return Ok(Received::Ignored);
        }
        let Some(Worded {
            command,
            project,
            share,
        }) = worded(field("text").unwrap_or_default().split_whitespace())
        else {
            return Ok(Received::Usage);
        };
        self.asked(
            destination,
            Placed {
                place: field("channel_id"),
                user: field("user_id"),
                url: field("response_url"),
            },
            command,
            project,
            share,
            false,
        )
    }

    /// What the button press `payload`, posted to `destination` or carried
    /// over Socket Mode, asks.
    ///
    /// # Errors
    ///
    /// As [`Interacting::received`].
    pub fn pressed(
        &self,
        destination: &DestinationName,
        payload: &Value,
    ) -> Result<Received, UnreadCommand> {
        if payload.get("type").and_then(Value::as_str) != Some("block_actions") {
            return Ok(Received::Ignored);
        }
        let id = |key: &str| {
            payload
                .get(key)
                .and_then(|object| object.get("id"))
                .and_then(Value::as_str)
        };
        let actions = payload
            .get("actions")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        if let Some(button) = actions.iter().find_map(|action| {
            OfferButton::pressed(action.get("action_id").and_then(Value::as_str)?)
        }) {
            return self.offer_pressed(
                destination,
                Placed {
                    place: id("channel"),
                    user: id("user"),
                    url: payload.get("response_url").and_then(Value::as_str),
                },
                (
                    self.workspace_of(payload),
                    payload
                        .get("container")
                        .and_then(|container| container.get("message_ts"))
                        .and_then(Value::as_str),
                ),
                button,
            );
        }
        let Some(project) = payload
            .get("actions")
            .and_then(Value::as_array)
            .and_then(|actions| {
                actions.iter().find(|action| {
                    action.get("action_id").and_then(Value::as_str) == Some(SUBSCRIBE)
                })
            })
            .and_then(|action| action.get("value"))
            .and_then(Value::as_str)
        else {
            return Ok(Received::Ignored);
        };
        self.asked(
            destination,
            Placed {
                place: id("channel"),
                user: id("user"),
                url: payload.get("response_url").and_then(Value::as_str),
            },
            Command::Subscribe,
            Some(project.to_owned()),
            false,
            true,
        )
    }

    /// The workspace a press `payload` names: the workspace the app is
    /// installed on, of its organization where the destination names one.
    /// An org-installed app's press names no workspace, and its post's
    /// channel, in the destination's own workspace, holds it there.
    fn workspace_of(&self, payload: &Value) -> Option<String> {
        let field = |object: &str, key: &str| {
            given(
                payload
                    .get(object)
                    .and_then(|object| object.get(key))
                    .and_then(Value::as_str),
            )
        };
        match &self.enterprise {
            Some(_) => field("enterprise", "id")
                .zip(field("team", "id").or(self.team.as_deref()))
                .map(|(enterprise, team)| workspace(Some(enterprise), team)),
            None => field("team", "id").map(str::to_owned),
        }
    }

    /// The press of `button` on the message `message` in the workspace
    /// `workspace`, at `placed`: a post's, or the answer's that carried
    /// it.
    fn offer_pressed(
        &self,
        destination: &DestinationName,
        placed: Placed<'_>,
        (workspace, message): (Option<String>, Option<&str>),
        button: OfferButton,
    ) -> Result<Received, UnreadCommand> {
        let answered = (button.stage != Stage::Pressed).then_some("");
        let (Some(place), Some(user), Some(url), Some(message)) = (
            given(placed.place),
            given(placed.user),
            placed.url,
            given(message).or(answered),
        ) else {
            return Err(UnreadCommand::Unplaced);
        };
        if !url.starts_with(&format!("{}/", self.hooks)) {
            return Err(UnreadCommand::Unplaced);
        }
        Ok(Received::Pressed {
            pressed: Box::new(Pressed {
                destination: destination.clone(),
                workspace,
                place: Place::new(place),
                message: message.to_owned(),
                user: user.to_owned(),
                button,
            }),
            replying: Replying {
                url: Secret::named("the press's response URL", url),
            },
        })
    }

    fn asked(
        &self,
        destination: &DestinationName,
        placed: Placed<'_>,
        command: Command,
        project: Option<String>,
        share: bool,
        toggles: bool,
    ) -> Result<Received, UnreadCommand> {
        let (Some(place), Some(user), Some(url)) =
            (given(placed.place), given(placed.user), placed.url)
        else {
            return Err(UnreadCommand::Unplaced);
        };
        if !url.starts_with(&format!("{}/", self.hooks)) {
            return Err(UnreadCommand::Unplaced);
        }
        Ok(Received::Asked {
            asked: Box::new(Asked {
                destination: destination.clone(),
                place: Place::new(place),
                user: user.to_owned(),
                command,
                project,
                share,
                toggles,
                member: None,
            }),
            replying: Replying {
                url: Secret::named("the command's response URL", url),
            },
        })
    }

    /// The response that says how to give a command, seen by the asker
    /// alone.
    #[must_use]
    pub fn usage(&self) -> String {
        let commands: Vec<&str> = self
            .interactions
            .commands
            .iter()
            .map(|command| command.name())
            .collect();
        json!({
            "response_type": "ephemeral",
            "text": format!(
                "Give {} {} with a project, and share to show the answer to the channel.",
                self.interactions.command,
                commands.join(" | ")
            ),
        })
        .to_string()
    }

    /// The request that answers the command `replying` names with `parts`,
    /// each within [`SECTION`], as one message seen by the asker alone
    /// unless `public`.
    #[must_use]
    pub fn answered(&self, replying: &Replying, parts: &[String], public: bool) -> Request {
        answer_request(replying, parts, public, None)
    }

    /// The request that answers the press `replying` names with `parts`
    /// and `button` after them, seen by the presser alone.
    #[must_use]
    pub fn answered_with(
        &self,
        replying: &Replying,
        parts: &[String],
        button: &AnswerButton,
    ) -> Request {
        answer_request(replying, parts, false, Some(button))
    }
}

/// The request that answers `replying` with `parts`, then `button` where
/// one is given, seen by the asker alone unless `public`.
fn answer_request(
    replying: &Replying,
    parts: &[String],
    public: bool,
    button: Option<&AnswerButton>,
) -> Request {
    let shown = BLOCKS - usize::from(button.is_some());
    let blocks: Vec<Value> = parts
        .iter()
        .take(shown)
        .map(|part| json!({ "type": "section", "text": { "type": "mrkdwn", "text": part } }))
        .chain(button.map(|button| {
            json!({
                "type": "actions",
                "elements": [{
                    "type": "button",
                    "action_id": button.id,
                    "style": "primary",
                    "text": { "type": "plain_text", "text": button.label },
                }],
            })
        }))
        .collect();
    let body = json!({
        "response_type": if public { "in_channel" } else { "ephemeral" },
        "replace_original": false,
        "text": parts.first().cloned().unwrap_or_default(),
        "blocks": blocks,
    });
    Request::new(Method::Post, SecretText::secret(replying.url.clone()))
        .header(
            "Content-Type",
            SecretText::plain("application/json; charset=utf-8"),
        )
        .identified(USER_AGENT)
        .body(body.to_string())
}

impl Interacting {
    /// The app manifest that sets a Slack app up to give herald its
    /// commands: over Socket Mode, or posted to `url` where herald serves
    /// them at `/interactions/<destination>`.
    #[must_use]
    pub fn manifest(&self, destination: &str, url: Option<&str>) -> String {
        let endpoint =
            url.map(|url| format!("{}/interactions/{destination}", url.trim_end_matches('/')));
        let commands: Vec<&str> = self
            .interactions
            .commands
            .iter()
            .map(|command| command.name())
            .collect();
        let mut command = json!({
            "command": self.interactions.command,
            "description": self.interactions.wording().text(Phrase::DescribeGroup),
            "usage_hint": format!("{} [project] [share]", commands.join(" | ")),
            "should_escape": false,
        });
        let mut interactivity = json!({ "is_enabled": true });
        if let (Some(endpoint), Some(command), Some(interactivity)) = (
            &endpoint,
            command.as_object_mut(),
            interactivity.as_object_mut(),
        ) {
            command.insert("url".to_owned(), json!(endpoint));
            interactivity.insert("request_url".to_owned(), json!(endpoint));
        }
        let name = self.interactions.name.as_deref().unwrap_or(DEFAULT_NAME);
        json!({
            "display_information": { "name": name },
            "features": {
                "bot_user": { "display_name": name, "always_online": false },
                "slash_commands": [command],
            },
            "oauth_config": {
                "scopes": {
                    "bot": web_api::bot_scopes(),
                },
            },
            "settings": {
                "interactivity": interactivity,
                "socket_mode_enabled": endpoint.is_none(),
                "org_deploy_enabled": false,
                "token_rotation_enabled": false,
            },
        })
        .to_string()
    }
}

/// The workspace an offer is bound to: the workspace `team`, of the
/// Enterprise Grid organization `enterprise` where there is one.
pub(crate) fn workspace(enterprise: Option<&str>, team: &str) -> String {
    enterprise.map_or_else(
        || team.to_owned(),
        |enterprise| format!("{enterprise}/{team}"),
    )
}

/// `field`, where it was given and is not empty.
fn given(field: Option<&str>) -> Option<&str> {
    field.filter(|field| !field.is_empty())
}

#[derive(Clone, Copy)]
struct Placed<'a> {
    place: Option<&'a str>,
    user: Option<&'a str>,
    url: Option<&'a str>,
}

/// The block holding the button, labelled `label`, that subscribes to
/// `project`, or unsubscribes a member already subscribed.
#[must_use]
pub fn subscribe_block(project: &str, label: &str) -> Value {
    json!({
        "type": "actions",
        "elements": [{
            "type": "button",
            "action_id": SUBSCRIBE,
            "value": project,
            "text": { "type": "plain_text", "text": label },
        }],
    })
}

/// The block holding a button for each offer `acts` carries, labelled as
/// `wording` words it, each naming its offer; each but Review opens Slack's
/// confirm dialog naming the pull request, its short head and what a press
/// will do (ADR-0098, ADR-0105).
#[must_use]
pub fn acts_block(acts: &Acts, wording: &Wording) -> Value {
    let elements: Vec<Value> = acts
        .offered
        .iter()
        .map(|offered| {
            let mut button = Map::new();
            button.insert("type".to_owned(), json!("button"));
            button.insert("action_id".to_owned(), json!(offered.button()));
            button.insert(
                "text".to_owned(),
                json!({ "type": "plain_text", "text": wording.label(offered) }),
            );
            if offered.verb.signs_in() {
                let doing = Doing {
                    verb: offered.verb,
                    repository: acts.target.repository.clone(),
                    number: acts.target.number,
                    head: acts.target.head.clone(),
                    job: acts.target.job.as_ref().map(|job| job.job.clone()),
                    snoozes: offered.snoozes,
                };
                let confirm = json!({
                    "title": { "type": "plain_text", "text": wording.text(Phrase::ConfirmTitle) },
                    "text": { "type": "plain_text", "text": wording.acting(&doing, str::to_owned) },
                    "confirm": { "type": "plain_text", "text": wording.text(Phrase::ConfirmButton) },
                    "deny": { "type": "plain_text", "text": wording.text(Phrase::CancelButton) },
                });
                button.insert("confirm".to_owned(), confirm);
            }
            Value::Object(button)
        })
        .collect();
    json!({ "type": "actions", "elements": elements })
}

/// Whether Slack took an answer, or else why not.
///
/// # Errors
///
/// What Slack said, where it refused or was unwell.
pub fn accepted(response: &Response) -> Result<(), String> {
    response.accepted(None, SLACK, || {
        quoted(&String::from_utf8_lossy(response.whole()))
    })
}

#[cfg(test)]
mod tests;
