//! Matrix's commands: what a member asked, read from the messages an
//! application service is pushed or a sync returns, and herald's answers as
//! the requests the homeserver takes (ADR-0016).

use std::fmt;

use herald_core::itself::USER_AGENT;
use herald_core::media;
use herald_core::{
    AnswerButton, Answering, Asked, DestinationName, Duration, OfferButton, OfferId, Place,
    Pressed, Stage, Text, Verb, Worded, convert, digest, status, unreserved, worded,
};
use herald_ports::{Answered as _, Asking as _};
use jiff::Timestamp;
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde_json::{Map, Value, json};

use crate::interactions::{Interactions, Via};
use crate::matrix::{MARKUP, MATRIX};
use crate::read::{UNNAMED, error_text, json, waited};
use crate::request::{BUTTON, CLIENT, HTML, MESSAGE, THREAD, segment};

/// How a Matrix destination takes and answers commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interacting {
    homeserver: String,
    interactions: Interactions,
    token: Secret<String>,
    homeserver_token: Option<Secret<String>>,
}

/// Where herald's answer to a command goes: the room it was given in,
/// relating to the message that gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replying {
    /// The room.
    pub room: String,
    /// The message that gave the command.
    pub event: String,
    /// The thread the message was given in, by the message it started
    /// under, where it was given in one; a press's post, under which its
    /// answer goes (ADR-0106).
    pub thread: Option<String>,
    /// What names the button the message presses.
    pub named: Named,
}

/// What names the button a message presses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// The message itself: a command, or a press of its post's button.
    Carried,
    /// herald's answer the message replies to, by its event id: a Done or a
    /// Confirm.
    Answer(String),
    /// Nothing: a Done or a Confirm that replies to no message.
    Unreplied,
}

/// What a message to herald gives: a command, or a press of a button, a
/// post's or an answer's, given as a reply (ADR-0106).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// A command.
    Asked(Asked, Replying),
    /// A press.
    Pressed(Box<Pressed>, Replying),
}

/// What a sync returned: the commands and presses given since the last,
/// and where the next sync starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Synced {
    /// Where the next sync starts.
    pub next: String,
    /// Each command and press given, with when the homeserver received it,
    /// where it says.
    pub heard: Vec<(Heard, Option<Timestamp>)>,
}

/// The word after the prefix that presses an answer's button at `stage`,
/// where an answer's button is pressed at it.
const fn pressing(stage: Stage) -> Option<&'static str> {
    match stage {
        Stage::Done => Some("done"),
        Stage::Confirmed => Some("confirm"),
        Stage::Pressed => None,
    }
}

/// The stage an answer's button is pressed at by `word`, where it is one.
fn staged(word: &str) -> Option<Stage> {
    [Stage::Done, Stage::Confirmed]
        .into_iter()
        .find(|stage| pressing(*stage) == Some(word))
}

/// How a message relates to others: the thread it is in, by its root, and
/// the message it replies to, where it truly replies to one rather than
/// falling back to the thread's latest for a client that shows no threads.
fn related(content: &Value) -> (Option<&str>, Option<&str>) {
    let Some(relates) = content.get("m.relates_to") else {
        return (None, None);
    };
    let thread = (text(relates, "rel_type") == Some(THREAD))
        .then(|| text(relates, "event_id"))
        .flatten();
    let falling_back = relates
        .get("is_falling_back")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let replied = relates
        .pointer("/m.in_reply_to/event_id")
        .and_then(Value::as_str)
        .filter(|_| !(thread.is_some() && falling_back));
    (thread, replied)
}

/// A message to herald, its prefix read: what it is read into.
struct Given<'a> {
    destination: &'a DestinationName,
    homeserver: &'a str,
    room: &'a str,
    id: &'a str,
    sender: &'a str,
    thread: Option<&'a str>,
    replied: Option<&'a str>,
}

impl Given<'_> {
    fn replying(&self, thread: Option<&str>, named: Named) -> Replying {
        Replying {
            room: self.room.to_owned(),
            event: self.id.to_owned(),
            thread: thread.map(ToOwned::to_owned),
            named,
        }
    }

    fn pressed(&self, message: &str, button: OfferButton) -> Pressed {
        Pressed {
            destination: self.destination.clone(),
            workspace: Some(self.homeserver.to_owned()),
            place: Place::new(self.room),
            message: message.to_owned(),
            user: self.sender.to_owned(),
            button,
        }
    }

    /// A press of the button at `stage` of herald's answer it replies to,
    /// whose verb and offer are read from that answer.
    fn answer_pressed(&self, stage: Stage) -> Heard {
        let named = self
            .replied
            .map_or(Named::Unreplied, |answer| Named::Answer(answer.to_owned()));
        let unread = OfferButton {
            verb: Verb::Review,
            id: OfferId::of_post((self.destination, self.room, self.id), Verb::Review, None),
            stage,
        };
        Heard::Pressed(
            Box::new(self.pressed(self.thread.unwrap_or(self.id), unread)),
            self.replying(self.thread, named),
        )
    }

    /// A press of the button of `verb` on the post it is a reply to, or in
    /// whose thread it is, a snooze's `rest` naming its length.
    fn post_pressed(&self, verb: Verb, rest: &[&str]) -> Option<Heard> {
        let snoozes = match (verb, rest) {
            (Verb::Snooze, [length]) => Some(Duration::parse(length)?.0),
            (verb, []) if verb != Verb::Snooze => None,
            _ => return None,
        };
        let post = self.thread.or(self.replied)?;
        let button = OfferButton {
            verb,
            id: OfferId::of_post((self.destination, self.room, post), verb, snoozes),
            stage: Stage::Pressed,
        };
        Some(Heard::Pressed(
            Box::new(self.pressed(post, button)),
            self.replying(Some(post), Named::Carried),
        ))
    }

    fn asked(&self, words: Vec<&str>) -> Option<Heard> {
        let Worded {
            command,
            project,
            share,
        } = worded(words.into_iter())?;
        Some(Heard::Asked(
            Asked {
                destination: self.destination.clone(),
                place: Place::new(self.room),
                user: self.sender.to_owned(),
                command,
                project,
                share,
                toggles: false,
                member: None,
            },
            self.replying(self.thread, Named::Carried),
        ))
    }
}

/// Why a transaction or a sync could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreadTransaction {
    /// The body is not a transaction or a sync's answer.
    NotEvents,
}

impl fmt::Display for UnreadTransaction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the body is not a Matrix transaction or sync")
    }
}

/// Whether `id` is a Matrix id with the `sigil` its kind starts with, and
/// a name after it.
fn named(id: &str, sigil: char) -> bool {
    id.strip_prefix(sigil).is_some_and(|name| !name.is_empty())
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

impl Interacting {
    /// How the destination on `homeserver` with `interactions` takes
    /// commands, acting with `token`: the application service's own where
    /// the homeserver pushes to herald, and the bot's where herald syncs.
    #[must_use]
    pub fn new(homeserver: &str, interactions: Interactions, token: Secret<String>) -> Self {
        Self {
            homeserver: homeserver.trim_end_matches('/').to_owned(),
            interactions,
            token,
            homeserver_token: None,
        }
    }

    /// How it takes commands, checking each transaction the homeserver
    /// pushes against `token`.
    #[must_use]
    pub fn presented(self, token: Option<Secret<String>>) -> Self {
        Self {
            homeserver_token: token,
            ..self
        }
    }

    /// The token the homeserver presents with each transaction, where it
    /// is set.
    #[must_use]
    pub fn homeserver_token(&self) -> Option<&Secret<String>> {
        self.homeserver_token.as_ref()
    }

    /// The homeserver's base URL.
    #[must_use]
    pub fn api(&self) -> &str {
        &self.homeserver
    }

    /// How it carries commands.
    #[must_use]
    pub fn via(&self) -> Via {
        self.interactions.via
    }

    /// The application service's user, by its localpart.
    #[must_use]
    pub fn sender(&self) -> &str {
        &self.interactions.sender
    }

    /// How it answers, whatever carries the commands.
    #[must_use]
    pub fn answering(&self) -> Answering {
        self.interactions.answering()
    }

    /// The commands and presses in the transaction `body` the homeserver
    /// pushed to `destination`, each with where its answer goes.
    ///
    /// # Errors
    ///
    /// When it is not a transaction.
    pub fn transaction(
        &self,
        destination: &DestinationName,
        body: &[u8],
    ) -> Result<Vec<Heard>, UnreadTransaction> {
        let value: Value =
            serde_json::from_slice(body).map_err(|_| UnreadTransaction::NotEvents)?;
        let events = value
            .get("events")
            .and_then(Value::as_array)
            .ok_or(UnreadTransaction::NotEvents)?;
        Ok(events
            .iter()
            .filter_map(|event| self.command(destination, text(event, "room_id")?, event))
            .collect())
    }

    /// The commands and presses in the sync answer `body`, read for
    /// `destination`, and where the next sync starts.
    ///
    /// # Errors
    ///
    /// When it is not a sync's answer.
    pub fn synced(
        &self,
        destination: &DestinationName,
        body: &[u8],
    ) -> Result<Synced, UnreadTransaction> {
        let value: Value =
            serde_json::from_slice(body).map_err(|_| UnreadTransaction::NotEvents)?;
        let next = text(&value, "next_batch")
            .ok_or(UnreadTransaction::NotEvents)?
            .to_owned();
        let heard = value
            .pointer("/rooms/join")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .flat_map(|(room, joined)| {
                joined
                    .pointer("/timeline/events")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|event| {
                        let heard = self.command(destination, room, event)?;
                        Some((heard, received(event)))
                    })
            })
            .collect();
        Ok(Synced { next, heard })
    }

    fn command(&self, destination: &DestinationName, room: &str, event: &Value) -> Option<Heard> {
        if text(event, "type") != Some(MESSAGE) {
            return None;
        }
        let content = event.get("content")?;
        if text(content, "msgtype") != Some("m.text") {
            return None;
        }
        if !named(room, '!') {
            return None;
        }
        let sender = text(event, "sender").filter(|sender| named(sender, '@'))?;
        if sender
            .strip_prefix('@')
            .and_then(|user| user.split_once(':'))
            .is_some_and(|(local, _)| local == self.interactions.sender)
        {
            return None;
        }
        let mut words = text(content, "body")?.split_whitespace();
        if words.next() != Some(self.interactions.prefix.as_str()) {
            return None;
        }
        let words: Vec<&str> = words.collect();
        let (thread, replied) = related(content);
        let given = Given {
            destination,
            homeserver: &self.homeserver,
            room,
            id: text(event, "event_id")?,
            sender,
            thread,
            replied,
        };
        match words.split_first() {
            Some((first, rest)) if let Some(stage) = staged(first) => {
                rest.is_empty().then(|| given.answer_pressed(stage))
            }
            Some((first, rest)) if let Some(verb) = Verb::named(first) => {
                given.post_pressed(verb, rest)
            }
            _ => given.asked(words),
        }
    }

    /// The requests reading what names the button of the press `replying`
    /// names: herald's own account, and the answer the press replies to,
    /// where it replies to one.
    #[must_use]
    pub fn press_reads(&self, replying: &Replying) -> Vec<Request> {
        let Named::Answer(answer) = &replying.named else {
            return Vec::new();
        };
        let (Ok(room), Ok(event)) = (segment(&replying.room), segment(answer)) else {
            return Vec::new();
        };
        let get = |path: String| {
            self.authorised(herald_ports::request(
                Method::Get,
                SecretText::plain(format!("{}{CLIENT}{path}", self.homeserver)),
            ))
        };
        vec![
            get("/account/whoami".to_owned()),
            get(format!("/rooms/{room}/event/{event}")),
        ]
    }

    /// `pressed`, and where its answer goes, with the button of herald's
    /// answer it replies to, as `answers` read it: herald's account, then
    /// the answer, which herald's account must have sent, whose button must
    /// be one of the stage the press names, and whose thread the press's
    /// answer goes in.
    ///
    /// # Errors
    ///
    /// Why the press names no button of herald's, to say to the presser.
    pub fn press_read(
        &self,
        mut pressed: Pressed,
        mut replying: Replying,
        answers: &[Response],
    ) -> Result<(Pressed, Replying), String> {
        let word = pressing(pressed.button.stage).unwrap_or_default();
        let given = format!("{} {word}", self.interactions.prefix);
        let answer = match &replying.named {
            Named::Carried => return Ok((pressed, replying)),
            Named::Unreplied => {
                return Err(format!("give {given} as a reply to herald's answer"));
            }
            Named::Answer(answer) => answer.clone(),
        };
        let [account, event] = answers else {
            return Err(format!("{given} could not be read through"));
        };
        let herald = (account.status == status::OK)
            .then(|| json(account))
            .and_then(|account| text(&account, "user_id").map(ToOwned::to_owned))
            .ok_or_else(|| UNNAMED.to_owned())?;
        if event.status != status::OK {
            return Err(format!(
                "the message {given} replies to cannot be read: {}",
                error_text(&json(event))
            ));
        }
        let found = json(event);
        let content = found.get("content").unwrap_or(&Value::Null);
        let button = (text(&found, "sender") == Some(herald.as_str()))
            .then(|| text(content, BUTTON).and_then(OfferButton::pressed))
            .flatten()
            .ok_or_else(|| format!("{given} replies to a message that is not herald's answer"))?;
        if button.stage != pressed.button.stage {
            let expected = pressing(button.stage).unwrap_or_default();
            return Err(format!(
                "the answer {given} replies to is pressed with {} {expected}",
                self.interactions.prefix
            ));
        }
        pressed.button = button;
        replying.thread = related(content).0.map(ToOwned::to_owned).or(Some(answer));
        replying.named = Named::Carried;
        Ok((pressed, replying))
    }

    fn authorised(&self, request: Request) -> Request {
        request.identified(USER_AGENT).bearing(self.token.clone())
    }

    /// The request for the messages given since `since`, or for where the
    /// next sync starts where it names none, waiting up to `wait`
    /// milliseconds for one.
    #[must_use]
    pub fn sync(&self, since: Option<&str>, wait: u32) -> Request {
        let mut url = format!(
            "{}{CLIENT}/sync?timeout={wait}&filter={}",
            self.homeserver,
            unreserved(&self.filter())
        );
        if let Some(since) = since {
            url.push_str("&since=");
            url.push_str(&unreserved(since));
        }
        self.authorised(herald_ports::request(Method::Get, SecretText::plain(url)))
    }

    /// How long a sync waits for a message, in milliseconds.
    #[must_use]
    pub fn sync_wait(&self) -> u32 {
        u32::try_from(self.interactions.sync_wait().as_millis()).unwrap_or(u32::MAX)
    }

    /// The filter a sync reads messages with: room messages alone, up to
    /// the timeline's limit, with no presence, account data or history
    /// before the sync began.
    fn filter(&self) -> String {
        let none = json!({ "types": [] });
        json!({
            "presence": none,
            "account_data": none,
            "room": {
                "timeline": { "types": [MESSAGE], "limit": self.interactions.timeline() },
                "state": none,
                "ephemeral": none,
                "account_data": none,
            },
        })
        .to_string()
    }

    /// The requests that answer the command `replying` names with `parts`:
    /// as a reply to it in the thread it was given in, where it was given in
    /// one, else in a thread under it unless `public`, else in the room as a
    /// reply to it. Each is sent once whatever retries it, by a transaction
    /// id drawn from the command and the part.
    #[must_use]
    pub fn answered(&self, replying: &Replying, parts: &[Text], public: bool) -> Vec<Request> {
        self.sent(replying, parts, public, None)
    }

    /// The requests that answer the press `replying` names with `parts`
    /// and `button`, as [`Self::answered`] answers in the post's thread:
    /// each carrying the button's id, which a reply to it presses, and the
    /// last told how to give that reply (ADR-0106).
    #[must_use]
    pub fn answered_with(
        &self,
        replying: &Replying,
        parts: &[Text],
        button: &AnswerButton,
    ) -> Vec<Request> {
        let mut parts = parts.to_vec();
        if let Some(word) = OfferButton::pressed(&button.id).and_then(|named| pressing(named.stage))
        {
            let command = format!("{} {word}", self.interactions.prefix);
            let told = self
                .interactions
                .wording()
                .reply_button(&button.label, &command);
            parts.push(convert(&told, MARKUP));
        }
        self.sent(replying, &parts, false, Some(&button.id))
    }

    fn sent(
        &self,
        replying: &Replying,
        parts: &[Text],
        public: bool,
        button: Option<&str>,
    ) -> Vec<Request> {
        let relates = match (&replying.thread, public) {
            (Some(thread), _) => json!({
                "rel_type": THREAD,
                "event_id": thread,
                "is_falling_back": false,
                "m.in_reply_to": { "event_id": replying.event },
            }),
            (None, true) => json!({ "m.in_reply_to": { "event_id": replying.event } }),
            (None, false) => json!({
                "rel_type": THREAD,
                "event_id": replying.event,
                "is_falling_back": true,
                "m.in_reply_to": { "event_id": replying.event },
            }),
        };
        let drawn: String = digest(&replying.event).chars().take(32).collect();
        let Ok(room) = crate::request::segment(&replying.room) else {
            return Vec::new();
        };
        parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let mut content = Map::new();
                content.insert("msgtype".to_owned(), json!("m.notice"));
                content.insert("body".to_owned(), json!(part.body));
                content.insert("m.mentions".to_owned(), json!({}));
                content.insert("m.relates_to".to_owned(), relates.clone());
                if let Some(html) = &part.html {
                    content.insert("format".to_owned(), json!(HTML));
                    content.insert("formatted_body".to_owned(), json!(html));
                }
                if let Some(button) = button {
                    content.insert(BUTTON.to_owned(), json!(button));
                }
                let url = format!(
                    "{}{CLIENT}/rooms/{room}/send/{MESSAGE}/herald.{drawn}.{index}",
                    self.homeserver
                );
                self.authorised(herald_ports::request(Method::Put, SecretText::plain(url)))
                    .header("Content-Type", SecretText::plain(media::JSON))
                    .body(Value::Object(content).to_string())
            })
            .collect()
    }

    /// The registration the homeserver's administrator installs for the
    /// destination `destination`: herald at `url`, with the tokens
    /// `homeserver` and `appservice`, owning its sender alone.
    #[must_use]
    pub fn registration(
        &self,
        destination: &str,
        url: &str,
        homeserver: &str,
        appservice: &str,
    ) -> String {
        let sender = &self.interactions.sender;
        let escaped: String = sender
            .chars()
            .flat_map(|character| {
                let special = matches!(character, '.' | '/' | '+' | '=' | '-');
                special
                    .then_some('\\')
                    .into_iter()
                    .chain(std::iter::once(character))
            })
            .collect();
        [
            format!("id: {}", quoted(&format!("herald-{destination}"))),
            format!("url: {}", quoted(url)),
            format!("as_token: {}", quoted(appservice)),
            format!("hs_token: {}", quoted(homeserver)),
            format!("sender_localpart: {}", quoted(sender)),
            format!("rate_limited: {}", self.interactions.rate_limited),
            "namespaces:".to_owned(),
            "  users:".to_owned(),
            "    - exclusive: true".to_owned(),
            format!("      regex: {}", quoted(&format!("@{escaped}:.*"))),
            "  rooms: []".to_owned(),
            "  aliases: []".to_owned(),
            String::new(),
        ]
        .join("\n")
    }
}

/// `value` as a single-quoted YAML scalar, in which nothing escapes but a
/// quote, written twice.
fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// Whether the homeserver took an answer, or else why not.
///
/// # Errors
///
/// What the homeserver said, where it refused or was unwell.
pub fn accepted(response: &Response) -> Result<(), String> {
    let body = json(response);
    response.accepted(waited(&body), MATRIX, || error_text(&body))
}

/// When the homeserver received `event`, as its `origin_server_ts` says in
/// milliseconds.
fn received(event: &Value) -> Option<Timestamp> {
    event
        .get("origin_server_ts")
        .and_then(Value::as_i64)
        .and_then(|millis| Timestamp::from_millisecond(millis).ok())
}

#[cfg(test)]
mod tests;
