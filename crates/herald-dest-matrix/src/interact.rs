//! Matrix's commands: what a member asked, read from the messages an
//! application service is pushed or a sync returns, and herald's answers as
//! the requests the homeserver takes (ADR-0016).

use std::collections::BTreeMap;
use std::fmt;

use herald_chat::refusal;
use herald_core::itself::USER_AGENT;
use herald_core::{
    AnswerButton, Answering, Asked, DestinationName, Duration, OfferButton, OfferId, Place,
    Pressed, Stage, Text, Verb, Worded, convert, digest, status, unreserved, worded,
};
use herald_ports::{Answered as _, Asking as _};
use jiff::Timestamp;
use lunarlight_chat::{
    Button, Error, Inbox, Limits, Pressing, Reply, Seen, Style, Target, Written,
};
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde_json::value::RawValue;
use serde_json::{Value, json};

use crate::interactions::{Interactions, Via};
use crate::matrix::{MARKUP, MATRIX};
use crate::read::{UNNAMED, error_text, json, text, waited};
use crate::request::{CLIENT, MESSAGE, THREAD};
use crate::target::{inside, once};

/// The prefix of the inbox that reads herald's answer back, and the label of
/// the button an answer carries: a press read back is under no prefix, and a
/// Matrix message shows no button.
const UNSEEN: &str = "herald";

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
    /// herald's answer the message replies to: a Done or a Confirm.
    Answer(Pressing),
    /// Nothing: a Done or a Confirm that replies to no message Matrix could
    /// name.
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

/// The members of a JSON object, each as it is written: what one holds is
/// read by itself, so one that cannot be read leaves the others.
type Members<'a> = BTreeMap<String, &'a RawValue>;

/// The members of `value`, none where it is no object.
fn members<'a>(value: Option<&&'a RawValue>) -> Members<'a> {
    value
        .and_then(|value| serde_json::from_str(value.get()).ok())
        .unwrap_or_default()
}

/// Each event `value` lists that can be read, or none where it is no list:
/// a member may send an event that nests deeper than herald reads, which
/// keeps no other from being read.
fn events(value: Option<&&RawValue>) -> Option<Vec<Value>> {
    let listed: Vec<&RawValue> = serde_json::from_str(value?.get()).ok()?;
    let read = listed
        .into_iter()
        .filter_map(|event| serde_json::from_str(event.get()).ok());
    Some(read.collect())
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
            .and_then(|answer| {
                let reply = Reply::kept(self.room, self.id, None).ok()?;
                Pressing::kept(&reply, answer, self.sender).ok()
            })
            .map_or(Named::Unreplied, Named::Answer);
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
        let body: Members<'_> =
            serde_json::from_slice(body).map_err(|_| UnreadTransaction::NotEvents)?;
        let events = events(body.get("events")).ok_or(UnreadTransaction::NotEvents)?;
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
        let body: Members<'_> =
            serde_json::from_slice(body).map_err(|_| UnreadTransaction::NotEvents)?;
        let next = body
            .get("next_batch")
            .and_then(|next| serde_json::from_str::<String>(next.get()).ok())
            .ok_or(UnreadTransaction::NotEvents)?;
        let mut heard = Vec::new();
        for (room, joined) in members(members(body.get("rooms")).get("join")) {
            let timeline = members(Some(&joined));
            let timeline = members(timeline.get("timeline"));
            for event in events(timeline.get("events")).unwrap_or_default() {
                let given = self.command(destination, &room, &event);
                heard.extend(given.map(|given| (given, received(&event))));
            }
        }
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

    /// The room `room`, as the account herald answers as.
    fn inside(&self, room: &str) -> Result<Target, Error> {
        inside(&self.homeserver, &self.token, room)
    }

    /// The requests reading what names the button of the press `replying`
    /// names: herald's own account, and the answer the press replies to,
    /// where it replies to one.
    ///
    /// # Errors
    ///
    /// Why they could not be written.
    pub fn press_reads(&self, replying: &Replying) -> Result<Vec<Request>, String> {
        let Named::Answer(pressing) = &replying.named else {
            return Ok(Vec::new());
        };
        self.inside(&replying.room)
            .and_then(|target| Ok(vec![target.whoami()?, target.pressed_answer(pressing)?]))
            .map_err(|error| refusal(&error))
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
        let replied = match &replying.named {
            Named::Carried => return Ok((pressed, replying)),
            Named::Unreplied => {
                return Err(format!("give {given} as a reply to herald's answer"));
            }
            Named::Answer(replied) => replied,
        };
        let [account, event] = answers else {
            return Err(format!("{given} could not be read through"));
        };
        let (target, inbox) = self
            .inside(&replying.room)
            .and_then(|target| {
                let herald = target.read_whoami(account)?;
                let inbox = Inbox::matrix(UNSEEN, herald.id().unwrap_or_default())?;
                Ok((target, inbox))
            })
            .map_err(|_| UNNAMED.to_owned())?;
        if event.status != status::OK {
            return Err(format!(
                "the message {given} replies to cannot be read: {}",
                error_text(&json(event))
            ));
        }
        let (button, thread) = inbox
            .read_press(&target, replied, event)
            .ok()
            .flatten()
            .and_then(|press| {
                let thread = press.reply().thread().map(ToOwned::to_owned);
                Some((OfferButton::pressed(press.action())?, thread))
            })
            .ok_or_else(|| format!("{given} replies to a message that is not herald's answer"))?;
        if button.stage != pressed.button.stage {
            let expected = pressing(button.stage).unwrap_or_default();
            return Err(format!(
                "the answer {given} replies to is pressed with {} {expected}",
                self.interactions.prefix
            ));
        }
        pressed.button = button;
        replying.thread = thread;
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
        self.authorised(Request::new(Method::Get, SecretText::plain(url)))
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
    ///
    /// # Errors
    ///
    /// Why they could not be written.
    pub fn answered(
        &self,
        replying: &Replying,
        parts: &[Text],
        public: bool,
    ) -> Result<Vec<Request>, String> {
        let seen = if public { Seen::Everyone } else { Seen::Asker };
        self.sent(replying, parts, seen, None)
            .map_err(|error| refusal(&error))
    }

    /// The requests that answer the press `replying` names with `parts`
    /// and `button`, as [`Self::answered`] answers in the post's thread:
    /// each carrying the button's id, which a reply to it presses, and the
    /// last told how to give that reply (ADR-0106).
    ///
    /// # Errors
    ///
    /// Why they could not be written.
    pub fn answered_with(
        &self,
        replying: &Replying,
        parts: &[Text],
        button: &AnswerButton,
    ) -> Result<Vec<Request>, String> {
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
        self.sent(replying, &parts, Seen::Asker, Some(&button.id))
            .map_err(|error| refusal(&error))
    }

    /// The requests that answer `replying` with `parts`, seen as `seen`
    /// says, each carrying the button whose id is `button`. Each part is a
    /// request of its own, whose transaction herald names, so an answer
    /// holds as many parts as it has and one sent again is the same message.
    fn sent(
        &self,
        replying: &Replying,
        parts: &[Text],
        seen: Seen,
        button: Option<&str>,
    ) -> Result<Vec<Request>, Error> {
        let target = self
            .inside(&replying.room)?
            .limits(Limits::new().message(usize::MAX));
        let reply = Reply::kept(&replying.room, &replying.event, replying.thread.as_deref())?;
        let button = button
            .map(|id| Button::action(UNSEEN, id, Style::default()))
            .transpose()?;
        let drawn: String = digest(&replying.event).chars().take(32).collect();
        let mut requests = Vec::new();
        for (index, part) in parts.iter().enumerate() {
            let line = Written::new(part.body());
            let line = part.html().map_or(line, |html| line.with_html(html));
            let written = target.answer_written_with(&reply, &[line], seen, button.as_slice())?;
            requests.extend(
                written
                    .into_iter()
                    .map(|request| under(once(request), &format!("herald.{drawn}.{index}"))),
            );
        }
        Ok(requests)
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

/// `request`, which sends a message, under the transaction `transaction`,
/// the last segment of its path.
fn under(mut request: Request, transaction: &str) -> Request {
    let url = request.url.expose().to_string();
    let sending = url.trim_end_matches(|letter| letter != '/');
    request.url = SecretText::plain(format!("{sending}{transaction}"));
    request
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
