//! The buttons a route offers on its posts that act on the forge, and the
//! offer each press names: bound to its post, its workspace and its
//! expiry, never naming a target itself (ADR-0098).

use std::collections::BTreeMap;
use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::event::Event;
use crate::interact::Place;
use crate::kind::{
    Attribute, COMMIT, HEAD, JOB_ID, Kind, NUMBER, PULL_LINK, REPOSITORY, RULE, RUN_ID,
};
use crate::route::{DestinationName, SourceName};

/// How many random bytes an offer's id is drawn from.
pub const OFFER_BYTES: usize = 16;

/// How many base64url characters an offer's id holds.
pub const OFFER_ID: usize = 22;

/// What every button id herald gives an offer starts with.
const BUTTON: &str = "herald:";

/// How long an offer lasts where its route says nothing.
pub const OFFER_LASTS: SignedDuration = SignedDuration::from_hours(7 * 24);

/// The longest an offer may last.
pub const OFFER_LASTS_MOST: SignedDuration = SignedDuration::from_hours(30 * 24);

/// What a button a route offers does.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Verb {
    /// Re-runs the failed job a re-run plan names, once (ADR-0068).
    Rerun,
    /// Adds the pull request to a merge queue whose gesture is a chat
    /// gesture (ADR-0087).
    Queue,
    /// Takes the pull request out of such a queue.
    Dequeue,
    /// Snoozes the nudges of the pull request for the offer's length.
    Snooze,
    /// Opens the pull request's review page for the presser, or, where
    /// its source approves as the person, approves it in their name
    /// (ADR-0098 decision 7).
    Review,
}

impl Verb {
    /// Every verb.
    pub const ALL: [Self; 5] = [
        Self::Rerun,
        Self::Queue,
        Self::Dequeue,
        Self::Snooze,
        Self::Review,
    ];

    /// The verb as a button's id writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rerun => "rerun",
            Self::Queue => "queue",
            Self::Dequeue => "dequeue",
            Self::Snooze => "snooze",
            Self::Review => "review",
        }
    }

    /// The phrase labelling its button.
    #[must_use]
    pub const fn label(self) -> crate::Phrase {
        match self {
            Self::Rerun => crate::Phrase::RerunButton,
            Self::Queue => crate::Phrase::QueueButton,
            Self::Dequeue => crate::Phrase::DequeueButton,
            Self::Snooze => crate::Phrase::SnoozeButton,
            Self::Review => crate::Phrase::ReviewButton,
        }
    }

    /// The phrase saying what a press of its button will do.
    #[must_use]
    pub const fn will(self) -> crate::Phrase {
        match self {
            Self::Rerun => crate::Phrase::RerunWill,
            Self::Queue => crate::Phrase::QueueWill,
            Self::Dequeue => crate::Phrase::DequeueWill,
            Self::Snooze => crate::Phrase::SnoozeWill,
            Self::Review => crate::Phrase::ApproveWill,
        }
    }

    /// The phrase saying what a press of its button did.
    #[must_use]
    pub const fn did(self) -> crate::Phrase {
        match self {
            Self::Rerun => crate::Phrase::Reran,
            Self::Queue => crate::Phrase::Queued,
            Self::Dequeue => crate::Phrase::Dequeued,
            Self::Snooze => crate::Phrase::Snoozed,
            Self::Review => crate::Phrase::Approved,
        }
    }

    /// Whether a press of its button always signs in at the forge and is
    /// confirmed first: every verb's but Review's, which does only where
    /// its source approves as the person (ADR-0098).
    #[must_use]
    pub const fn signs_in(self) -> bool {
        !matches!(self, Self::Review)
    }

    /// The verb `name` writes.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|verb| verb.name() == name)
    }
}

/// What a route's `act` names: the buttons of one kind its posts carry.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Act {
    /// Re-run, on a re-run plan's post.
    Rerun,
    /// A Snooze for each length the route lists, on a nudge's post.
    Snooze,
    /// Queue and Dequeue, on the post of a pull request whose repository has
    /// a merge queue taking a chat gesture.
    Queue,
    /// Review, on a pull request's post.
    Review,
}

impl Act {
    /// Every act.
    pub const ALL: [Self; 4] = [Self::Rerun, Self::Snooze, Self::Queue, Self::Review];

    /// The verbs of the buttons it offers.
    #[must_use]
    pub const fn verbs(self) -> &'static [Verb] {
        match self {
            Self::Rerun => &[Verb::Rerun],
            Self::Snooze => &[Verb::Snooze],
            Self::Queue => &[Verb::Queue, Verb::Dequeue],
            Self::Review => &[Verb::Review],
        }
    }

    /// The act as a config writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rerun => "rerun",
            Self::Snooze => "snooze",
            Self::Queue => "queue",
            Self::Review => "review",
        }
    }
}

/// How a press is confirmed where the platform has no confirm dialog
/// (ADR-0105).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Confirm {
    /// The sign-in answer names what will happen, and its Done press
    /// confirms.
    #[default]
    SignIn,
    /// A Confirm answer, with its own button, comes before the sign-in.
    Answer,
    /// The sign-in answer gives the code and the forge's page alone.
    None,
}

/// Where the line a press's step is told in goes (ADR-0108).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ActLine {
    /// A reply in the post's thread.
    Thread,
    /// A message the channel shows: on Slack the thread reply also sent to
    /// the channel, on Microsoft Teams a message of its own.
    Channel,
    /// On Discord, a reply to the post in its channel.
    Reply,
    /// No line.
    None,
}

impl ActLine {
    /// The line as a config writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Thread => "thread",
            Self::Channel => "channel",
            Self::Reply => "reply",
            Self::None => "none",
        }
    }
}

/// The lengths a snooze offers where a route lists none: a day and a week.
pub const SNOOZE: [SignedDuration; 2] = [
    SignedDuration::from_hours(24),
    SignedDuration::from_hours(7 * 24),
];

/// The most lengths a route's snooze offers.
pub const SNOOZE_MOST: usize = 3;

/// The shortest a snooze lasts.
pub const SNOOZE_SHORTEST: SignedDuration = SignedDuration::from_hours(1);

/// The longest a snooze lasts: the longest an offer lasts.
pub const SNOOZE_LONGEST: SignedDuration = OFFER_LASTS_MOST;

/// How many characters of a head commit a press names.
pub const SHORT_HEAD: usize = 7;

/// The first [`SHORT_HEAD`] characters of `head`.
#[must_use]
pub fn short_head(head: &str) -> &str {
    head.char_indices()
        .nth(SHORT_HEAD)
        .map_or(head, |(end, _)| &head[..end])
}

/// `lasts` in words, as a snooze button and a sign-in name it: whole
/// weeks, else whole days, else whole hours, else minutes, `a` for one.
#[must_use]
pub fn in_words(lasts: SignedDuration) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    const WEEK: i64 = 7 * DAY;
    let seconds = lasts.as_secs();
    let (count, unit) = [(WEEK, "week"), (DAY, "day"), (HOUR, "hour")]
        .into_iter()
        .find(|(length, _)| seconds >= *length && seconds % length == 0)
        .map_or((seconds / MINUTE, "minute"), |(length, unit)| {
            (seconds / length, unit)
        });
    match (count, unit) {
        (1, "hour") => "an hour".to_owned(),
        (1, unit) => format!("a {unit}"),
        (count, unit) => format!("{count} {unit}s"),
    }
}

/// The domain [`OfferId::of_post`] digests under.
const POSTED: &[u8] = b"herald offer of a post\n";

/// An offer's id: [`OFFER_ID`] base64url characters drawn from
/// [`OFFER_BYTES`] random bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct OfferId(String);

impl OfferId {
    /// The id `bytes` write.
    #[must_use]
    pub fn drawn(bytes: [u8; OFFER_BYTES]) -> Self {
        Self(URL_SAFE_NO_PAD.encode(bytes))
    }

    /// The id of the offer of `verb`, snoozing for `snoozes` where it is a
    /// snooze, on the post `message` in `place` on `destination`, where no
    /// button carries an id: the same post and verb always name the same
    /// offer, so a command given as a reply to the post names it
    /// (ADR-0106 decision 3).
    #[must_use]
    pub fn of_post(
        (destination, place, message): (&DestinationName, &str, &str),
        verb: Verb,
        snoozes: Option<SignedDuration>,
    ) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(POSTED);
        let seconds = snoozes.map_or_else(String::new, |length| length.as_secs().to_string());
        for part in [destination.as_str(), place, message, verb.name(), &seconds] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        let mut bytes = [0; OFFER_BYTES];
        for (byte, digested) in bytes.iter_mut().zip(hasher.finalize()) {
            *byte = digested;
        }
        Self::drawn(bytes)
    }

    /// The id `text` writes, where it is one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        (text.len() == OFFER_ID
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
            && URL_SAFE_NO_PAD.decode(text).is_ok())
        .then(|| Self(text.to_owned()))
    }

    /// The id as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for OfferId {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or("not an offer's id")
    }
}

impl From<OfferId> for String {
    fn from(id: OfferId) -> Self {
        id.0
    }
}

impl fmt::Display for OfferId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A button a post carries: its verb, the offer it names, and the length
/// a snooze lasts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// What it does.
    pub verb: Verb,
    /// The offer it names.
    pub id: OfferId,
    /// How long it snoozes, where it is a snooze.
    pub snoozes: Option<SignedDuration>,
}

impl Offered {
    /// The button's id: `herald:<verb>:<offer id>`.
    #[must_use]
    pub fn button(&self) -> String {
        self.pressing(Stage::Pressed).id()
    }

    /// What a press of it at `stage` names.
    #[must_use]
    pub fn pressing(&self, stage: Stage) -> OfferButton {
        OfferButton {
            verb: self.verb,
            id: self.id.clone(),
            stage,
        }
    }
}

/// Where a press stands: the post's button, an answer's Confirm, or an
/// answer's Done once its presser signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The post's own button.
    Pressed,
    /// The Confirm button of the answer to that press (ADR-0105).
    Confirmed,
    /// The Done button of the sign-in answer.
    Done,
}

impl Stage {
    /// What a button's id ends with at this stage, after its offer.
    const fn suffix(self) -> &'static str {
        match self {
            Self::Pressed => "",
            Self::Confirmed => ":confirm",
            Self::Done => ":done",
        }
    }
}

/// A button herald gives that names an offer: a post's, or an answer's
/// Confirm or Done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferButton {
    /// The verb of the offer's button.
    pub verb: Verb,
    /// The offer it names.
    pub id: OfferId,
    /// Where the press stands.
    pub stage: Stage,
}

impl OfferButton {
    /// Its id: `herald:<verb>:<offer id>`, then `:confirm` or `:done`
    /// where it is an answer's.
    #[must_use]
    pub fn id(&self) -> String {
        format!(
            "{BUTTON}{}:{}{}",
            self.verb.name(),
            self.id,
            self.stage.suffix()
        )
    }

    /// The button `id` names, where it is one of herald's offers.
    #[must_use]
    pub fn pressed(id: &str) -> Option<Self> {
        let (verb, rest) = id.strip_prefix(BUTTON)?.split_once(':')?;
        let (offer, stage) = match rest.split_once(':') {
            None => (rest, Stage::Pressed),
            Some((offer, "confirm")) => (offer, Stage::Confirmed),
            Some((offer, "done")) => (offer, Stage::Done),
            Some(_) => return None,
        };
        Some(Self {
            verb: Verb::named(verb)?,
            id: OfferId::parse(offer)?,
            stage,
        })
    }
}

/// What an offer is of: a pull request on a forge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// The forge's host, with its port where it is not https's.
    pub host: String,
    /// The repository's full path.
    pub repository: String,
    /// The pull request's number.
    pub number: u64,
    /// The head commit the post was of, where the event names it.
    pub head: Option<String>,
    /// The page the presser reviews it at.
    pub page: String,
    /// The source the post's event reached herald through: a forge
    /// source, or the rule whose plan or nudge it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceName>,
    /// The rule whose plan or nudge the post is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// The job a re-run plan names, with its run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<PlannedJob>,
}

/// The job a re-run plan names: its run's forge id and its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlannedJob {
    /// The run's id on its forge.
    pub run: String,
    /// The job's id.
    pub job: String,
}

impl Target {
    /// The pull request `event` names, where it names one on a forge whose
    /// review page herald knows: GitHub's and Forgejo's "Files changed",
    /// GitLab's merge request page, where Approve is. A rule's event, which
    /// has no origin, is of the forge `ruled` names, a kind of source, and
    /// of the host its pull request's page names, read through the source
    /// `ruled` names beside it.
    #[must_use]
    pub fn of(event: &Event, ruled: Option<(&SourceName, &str)>) -> Option<Self> {
        let pulled = event.links().get(PULL_LINK)?;
        let (forge, host, source) = match (event.origin(), ruled) {
            (Some(origin), _) => (
                origin.forge.as_str(),
                origin.host.clone(),
                origin.source.clone(),
            ),
            (None, Some((source, forge))) => (
                forge,
                crate::Address::parse(pulled)?.authority(),
                Some(source.clone()),
            ),
            (None, None) => return None,
        };
        let pull = pulled;
        let page = match forge {
            "github" | "forgejo" => format!("{pull}/files"),
            "gitlab" => pull.clone(),
            _ => return None,
        };
        let Some(Attribute::Number(number)) = event.attribute(NUMBER) else {
            return None;
        };
        let text = |name: &str| match event.attribute(name) {
            Some(Attribute::Text(text)) => Some(text.clone()),
            _ => None,
        };
        let head = match event.kind() {
            kind if kind == &Kind::PULL_REQUEST => text(COMMIT),
            kind if kind == &Kind::RERUN => text(HEAD),
            _ => None,
        };
        let job = text(RUN_ID)
            .zip(text(JOB_ID))
            .map(|(run, job)| PlannedJob { run, job });
        Some(Self {
            host,
            repository: event.origin().map_or_else(
                || text(REPOSITORY),
                |origin| Some(origin.repository.clone()),
            )?,
            number: number.as_u64()?,
            head,
            page,
            source,
            rule: text(RULE),
            job,
        })
    }
}

/// The buttons a post carries that act, and what they act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acts {
    /// What they act on.
    pub target: Target,
    /// Each button, by the order of its verb.
    pub offered: Vec<Offered>,
    /// How long each offer lasts once posted.
    pub lasts: SignedDuration,
    /// How a press is confirmed where the platform has no confirm dialog.
    pub confirm: Confirm,
}

/// The offer a post's button names, written once the post landed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    /// Its id.
    pub id: OfferId,
    /// What its button does.
    pub verb: Verb,
    /// The destination the post is on.
    pub destination: DestinationName,
    /// The destination's workspace: a Slack team, a Discord server or a
    /// Microsoft Entra tenant.
    pub workspace: String,
    /// The channel the post is in.
    pub channel: String,
    /// The post's id.
    pub message: String,
    /// What it acts on.
    pub target: Target,
    /// When it ends.
    pub expires: Timestamp,
    /// How a press is confirmed where the platform has no confirm dialog.
    #[serde(default)]
    pub confirm: Confirm,
    /// How long a press snoozes, where its button is a snooze.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snoozes: Option<SignedDuration>,
    /// Each presser signing in at the forge, by their id on the platform.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub signing: BTreeMap<String, PendingSignIn>,
    /// The SHA-256 of each presser's hand-over capability, by their id on
    /// the platform, kept until the offer ends or the capability is spent
    /// (ADR-0110).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub handing: BTreeMap<String, String>,
    /// When a presser signed in and its work was taken in hand, where one
    /// was.
    pub pressed: Option<Timestamp>,
    /// The route that made the post, which says how a press's step is told
    /// (ADR-0108); an offer naming none tells no step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<crate::RouteId>,
}

impl PendingSignIn {
    /// The sign-in of the device code sealed as `sealed`, expiring at
    /// `expires`, asked after at most once each `interval` seconds.
    #[must_use]
    pub fn new(sealed: &[u8], expires: Timestamp, interval: u64) -> Self {
        Self {
            sealed: base64::engine::general_purpose::STANDARD.encode(sealed),
            expires,
            interval,
        }
    }

    /// The sealed device code's bytes, where they are base64.
    #[must_use]
    pub fn sealed_bytes(&self) -> Option<Vec<u8>> {
        base64::engine::general_purpose::STANDARD
            .decode(&self.sealed)
            .ok()
    }
}

/// A presser's sign-in at the forge, kept until its code expires: the
/// device code, sealed, and how often the forge may be asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingSignIn {
    /// The device code, sealed, as base64.
    pub sealed: String,
    /// When its code expires.
    pub expires: Timestamp,
    /// The least time between asks, in seconds.
    pub interval: u64,
}

/// A press of a button a post carries, as a destination verified it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pressed {
    /// The destination it was pressed on.
    pub destination: DestinationName,
    /// The workspace it was pressed in, as the platform names it.
    pub workspace: Option<String>,
    /// The channel, or the thread, the post is in.
    pub place: Place,
    /// The post's id.
    pub message: String,
    /// The presser's id on the platform.
    pub user: String,
    /// The button pressed.
    pub button: OfferButton,
}

/// The nudges a snooze is of: a rule's, of one pull request.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnoozeKey {
    /// The rule.
    pub rule: String,
    /// The forge's host.
    pub host: String,
    /// The repository's full path.
    pub repository: String,
    /// The pull request's number.
    pub number: u64,
}

impl fmt::Display for SnoozeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}/{}/{}/pull/{}",
            self.rule, self.host, self.repository, self.number
        )
    }
}

/// A rule's nudges of a pull request snoozed by a press: until when, and
/// by whom on the forge (ADR-0098).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snoozed {
    /// What it snoozes.
    pub key: SnoozeKey,
    /// When it ends.
    pub until: Timestamp,
    /// The presser's login on the forge.
    pub by: String,
}

/// Why a press does not reach its offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unbound {
    /// herald keeps no offer by the id the button names.
    Unknown,
    /// The press was made on another destination.
    Destination,
    /// The press was made in another workspace.
    Workspace,
    /// The press was made on another post, or the button of another
    /// verb.
    Post,
    /// The offer has ended.
    Expired,
}

impl fmt::Display for Unbound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unknown => "herald keeps no offer for this button",
            Self::Destination => "the button was pressed on another destination than its post's",
            Self::Workspace => "the button was pressed in another workspace than its post's",
            Self::Post => "the button was pressed on another post than the one it was offered on",
            Self::Expired => "the offer has ended",
        })
    }
}

impl Offer {
    /// Why `pressed` at `now` does not reach it, where it does not: an
    /// answer's Confirm or Done, given to the presser alone in the post's
    /// channel, is bound to that channel and not to the post.
    ///
    /// # Errors
    ///
    /// The first of its bounds the press is outside.
    pub fn reached(&self, pressed: &Pressed, now: Timestamp) -> Result<(), Unbound> {
        if pressed.destination != self.destination {
            return Err(Unbound::Destination);
        }
        if pressed.workspace.as_deref() != Some(self.workspace.as_str()) {
            return Err(Unbound::Workspace);
        }
        let answered = pressed.button.stage != Stage::Pressed;
        if !pressed.place.is(&self.channel) || !(answered || pressed.message == self.message) {
            return Err(Unbound::Post);
        }
        if pressed.button.verb != self.verb {
            return Err(Unbound::Post);
        }
        if now >= self.expires {
            return Err(Unbound::Expired);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
