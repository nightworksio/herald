//! What herald did with each event and each press of a button that acts,
//! and how many inbound requests it refused, kept per UTC day: a closed
//! list of fields, never what an event or a request said (ADR-0099).

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::{Verb, Visibility, utc_day};

/// The run that did it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunKind {
    /// `herald announce`.
    Announce,
    /// `herald poll`.
    Poll,
    /// A scheduled round a host asked for.
    Round,
    /// `herald server`, or a host answering its requests.
    Server,
    /// `herald merge-queue`, reading or stepping the merge queues.
    Merge,
}

impl RunKind {
    /// Every run.
    pub const ALL: [Self; 5] = [
        Self::Announce,
        Self::Poll,
        Self::Round,
        Self::Server,
        Self::Merge,
    ];

    /// The run as an entry names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Announce => "announce",
            Self::Poll => "poll",
            Self::Round => "round",
            Self::Server => "server",
            Self::Merge => "merge",
        }
    }
}

/// One thing herald did, when and in which run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Happened {
    /// When.
    pub at: Timestamp,
    /// The run.
    pub run: RunKind,
    /// What it did.
    pub did: Happening,
}

/// What an entry tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "entry", rename_all = "lowercase", deny_unknown_fields)]
pub enum Happening {
    /// An event announced to the routes that take it.
    Event {
        /// Its source.
        source: String,
        /// Its identity.
        identity: String,
        /// Its kind.
        kind: String,
        /// Its project.
        project: String,
        /// Who may see it, where the event says.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        visibility: Option<Visibility>,
        /// The repository or package it is of, where its source says.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        origin: Option<OfRepository>,
        /// What each route did with it; none where no route took it.
        routes: Vec<Routed>,
    },
    /// A press of a button that acts (ADR-0098).
    Press {
        /// The destination it was pressed on.
        destination: String,
        /// The workspace it was pressed in, where the platform names one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace: Option<String>,
        /// The presser's id on the platform.
        chat: String,
        /// The button's verb.
        verb: Verb,
        /// The presser's login on the pull request's forge, where the
        /// operator names one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        login: Option<String>,
        /// The login the presser signed in at the forge as, where they did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signed_in: Option<String>,
        /// The job a re-run names, where it names one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        job: Option<String>,
        /// The pull request it acts on, where its offer is kept.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pull: Option<OnPull>,
        /// How it was answered.
        answer: PressAnswer,
    },
}

/// How many inbound requests to one place were refused for one reason
/// before they were read, kept apart from the day's entries so no
/// refusal takes an entry's place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefusedRequests {
    /// What they were sent to, by the config's name for it: a source's or
    /// a GitHub App's webhook, an app, a destination's interactions, or
    /// `inbox` for herald's actors.
    pub to: String,
    /// Why they were refused.
    pub why: Unadmitted,
    /// How many.
    pub count: u64,
    /// When the last of them counted was.
    pub last: Timestamp,
}

/// What one route did with an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Routed {
    /// The route's id.
    pub route: String,
    /// What it did.
    pub outcome: Routing,
    /// How many steps this run landed.
    pub steps: u32,
}

impl Routed {
    /// What the route did, in words, with the steps it landed.
    #[must_use]
    pub fn said(&self) -> String {
        let said = match &self.outcome {
            Routing::Skipped { why } => format!("skipped: {why}"),
            Routing::Gathered { due } => format!("gathered, due {due}"),
            Routing::Held { until } => format!("held until {until}"),
            Routing::Quieted { until } => format!("held for quiet hours until {until}"),
            Routing::Sealed { stopped: true } => "sealed, stopped".to_owned(),
            Routing::Stopped { reason } => format!("stopped: {}", reason.name()),
            outcome => outcome.name().to_owned(),
        };
        match self.steps {
            0 => said,
            steps => format!("{said} ({steps} landed)"),
        }
    }
}

/// What a route did with an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "lowercase", deny_unknown_fields)]
pub enum Routing {
    /// Every step it asked for landed.
    Sent,
    /// An earlier run announced it.
    Already,
    /// It edits an announcement the route never made.
    Unedited,
    /// The route passed over it, for this reason.
    Skipped {
        /// Why.
        why: String,
    },
    /// It joined a group announced when due.
    Gathered {
        /// When the group is due.
        due: Timestamp,
    },
    /// Another run holds it.
    Held {
        /// When its hold lapses.
        until: Timestamp,
    },
    /// The route held it for its quiet hours (ADR-0096).
    Quieted {
        /// When they end.
        until: Timestamp,
    },
    /// It went to a route a view's advisories section was sent to, what it
    /// did sealed (ADR-0067).
    Sealed {
        /// Whether it stopped.
        stopped: bool,
    },
    /// It stopped part-way; the next run sends what remains.
    Stopped {
        /// Why.
        reason: Halted,
    },
}

impl Routing {
    /// The outcome as `herald status --outcome` names it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Already => "already",
            Self::Unedited => "unedited",
            Self::Skipped { .. } => "skipped",
            Self::Gathered { .. } => "gathered",
            Self::Held { .. } => "held",
            Self::Quieted { .. } => "quieted",
            Self::Sealed { .. } => "sealed",
            Self::Stopped { .. } => "stopped",
        }
    }
}

/// Why a route stopped part-way, by its kind alone: what a destination
/// answered is never kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Halted {
    /// The destination asked to be asked again later.
    RetryAfter,
    /// The destination refused a step.
    Refused,
    /// The destination could not be reached.
    Unreachable,
    /// The destination's own posts could not be read back.
    Unread,
    /// The store could not be read or written.
    Store,
    /// A template could not render the event.
    Template,
    /// A marker could not be computed.
    Marker,
    /// An offer could not be drawn or kept.
    Offer,
    /// An envelope could not be proved.
    Proof,
    /// A polled source could not be read.
    Source,
    /// A polled source's forge answered that its rate limit was reached.
    RateLimited,
    /// The host's limit on the run's time or outbound requests was near.
    Limit,
}

impl Halted {
    /// The reason as an entry names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::RetryAfter => "retry-after",
            Self::Refused => "refused",
            Self::Unreachable => "unreachable",
            Self::Unread => "unread",
            Self::Store => "store",
            Self::Template => "template",
            Self::Marker => "marker",
            Self::Offer => "offer",
            Self::Proof => "proof",
            Self::Source => "source",
            Self::RateLimited => "rate-limited",
            Self::Limit => "limit",
        }
    }
}

/// The pull request a press acts on: its forge, repository, number and
/// head; never its page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnPull {
    /// The forge's host.
    pub host: String,
    /// The repository's full path.
    pub repository: String,
    /// The pull request's number.
    pub number: u64,
    /// The head commit, where the offer names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
}

/// The repository an event is of, or the package: its forge's or
/// registry's host and its full path or name; never its page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfRepository {
    /// The forge's or registry's host.
    pub host: String,
    /// The repository's full path, or the package's name.
    pub repository: String,
}

impl OfRepository {
    /// Where `origin` says an event is from.
    #[must_use]
    pub fn of(origin: &crate::Origin) -> Self {
        Self {
            host: origin.host.clone(),
            repository: origin.repository.clone(),
        }
    }
}

/// How a press was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PressAnswer {
    /// The presser was given what the button does.
    Given,
    /// herald keeps no offer by the button's id.
    Unknown,
    /// Pressed on another destination than its post's.
    Destination,
    /// Pressed in another workspace than its post's.
    Workspace,
    /// Pressed on another post.
    Post,
    /// Its offer had ended.
    Expired,
    /// The presser has no login the operator names on its forge.
    Unpeopled,
    /// The store could not answer it.
    Unavailable,
    /// The presser was asked to confirm it.
    Confirming,
    /// The presser was shown how to sign in at the forge.
    SigningIn,
    /// No sign-in of the presser was kept.
    Unsigned,
    /// The presser had not finished signing in.
    Unfinished,
    /// The presser signed in as another login than the one named.
    Differs,
    /// Its offer was taken in hand already.
    InHand,
    /// It did nothing, refused by a check made before its step.
    Refused,
    /// Its step was taken.
    Done,
    /// The presser was shown how to hand over their Approve token
    /// (ADR-0110).
    HandingOver,
    /// The stored token approved as someone else, and was deleted
    /// (ADR-0110).
    Unowned,
}

impl PressAnswer {
    /// The answer as `herald status --outcome` names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Given => "given",
            Self::Unknown => "unknown",
            Self::Destination => "destination",
            Self::Workspace => "workspace",
            Self::Post => "post",
            Self::Expired => "expired",
            Self::Unpeopled => "unpeopled",
            Self::Unavailable => "unavailable",
            Self::Confirming => "confirming",
            Self::SigningIn => "signing-in",
            Self::Unsigned => "unsigned",
            Self::Unfinished => "unfinished",
            Self::Differs => "differs",
            Self::InHand => "in-hand",
            Self::Refused => "refused",
            Self::Done => "done",
            Self::HandingOver => "handing-over",
            Self::Unowned => "unowned",
        }
    }
}

impl From<crate::Unbound> for PressAnswer {
    fn from(unbound: crate::Unbound) -> Self {
        match unbound {
            crate::Unbound::Unknown => Self::Unknown,
            crate::Unbound::Destination => Self::Destination,
            crate::Unbound::Workspace => Self::Workspace,
            crate::Unbound::Post => Self::Post,
            crate::Unbound::Expired => Self::Expired,
        }
    }
}

/// Why an inbound request was refused before it was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unadmitted {
    /// Its signature did not verify.
    Unverified,
    /// It replayed one already admitted.
    Replay,
}

impl Unadmitted {
    /// The refusal as `herald status --outcome` names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unverified => "unverified",
            Self::Replay => "replay",
        }
    }
}

impl Happened {
    /// What `herald status --outcome` matches it by: each route's outcome
    /// of an event, `unrouted` where none took it, or a press's answer.
    #[must_use]
    pub fn outcomes(&self) -> Vec<&'static str> {
        match &self.did {
            Happening::Event { routes, .. } if routes.is_empty() => vec![UNROUTED],
            Happening::Event { routes, .. } => {
                routes.iter().map(|routed| routed.outcome.name()).collect()
            }
            Happening::Press { answer, .. } => vec![answer.name()],
        }
    }

    /// Whether it may be shown where private rows are withheld: an event
    /// the source says is public. A press names no visibility, so it is
    /// private.
    #[must_use]
    pub const fn public(&self) -> bool {
        match &self.did {
            Happening::Event { visibility, .. } => matches!(visibility, Some(Visibility::Public)),
            Happening::Press { .. } => false,
        }
    }

    /// Whether a route stopped part-way in it.
    #[must_use]
    pub fn stopped(&self) -> bool {
        matches!(&self.did, Happening::Event { routes, .. } if routes.iter().any(|routed| matches!(routed.outcome, Routing::Stopped { .. } | Routing::Sealed { stopped: true })))
    }
}

/// What an event no route took is matched by.
pub const UNROUTED: &str = "unrouted";

/// Every outcome `herald status --outcome` matches: a route's, an event's
/// no route took, a press's answer and a refused request's reason.
pub const OUTCOMES: [&str; 30] = [
    "sent",
    "already",
    "unedited",
    "skipped",
    "gathered",
    "held",
    "quieted",
    "sealed",
    "stopped",
    UNROUTED,
    "given",
    "unknown",
    "destination",
    "workspace",
    "post",
    "expired",
    "unpeopled",
    "unavailable",
    "confirming",
    "signing-in",
    "unsigned",
    "unfinished",
    "differs",
    "in-hand",
    "refused",
    "done",
    "handing-over",
    "unowned",
    "unverified",
    "replay",
];

/// How much activity a store keeps: how many entries a day, the rest
/// counted, for how long, and how often the requests refused at one place
/// for one reason are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivityBounds {
    /// The most entries one day keeps.
    pub most: usize,
    /// How long a day is kept.
    pub kept: SignedDuration,
    /// How often, at most, the requests refused at one place for one
    /// reason are written (ADR-0104).
    pub refusals_every: SignedDuration,
}

impl ActivityBounds {
    /// The most entries a day keeps where the config says not.
    pub const MOST: usize = 2000;
    /// The most entries a day may be set to keep.
    pub const MOST_ALLOWED: usize = 10_000;
    /// How long a day is kept where the config says not: 14 days.
    pub const KEPT: SignedDuration = SignedDuration::from_hours(14 * 24);
    /// The longest a day may be kept: 365 days.
    pub const KEPT_ALLOWED: SignedDuration = SignedDuration::from_hours(365 * 24);
    /// How often refused requests are written where the config says not,
    /// and the most often they may be set to be: once a minute.
    pub const REFUSALS_EVERY: SignedDuration = SignedDuration::from_mins(1);
    /// The longest refused requests may be held before they are written:
    /// an hour.
    pub const REFUSALS_EVERY_LONGEST: SignedDuration = SignedDuration::from_hours(1);
}

impl Default for ActivityBounds {
    fn default() -> Self {
        Self {
            most: Self::MOST,
            kept: Self::KEPT,
            refusals_every: Self::REFUSALS_EVERY,
        }
    }
}

/// What herald did on one UTC day.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActivityDay {
    /// The day, as `YYYY-MM-DD` in UTC.
    pub day: String,
    /// Its entries, oldest first.
    pub entries: Vec<Happened>,
    /// How many more there were, counted but not kept.
    #[serde(default)]
    pub more: u64,
    /// The requests refused before they were read, by where they were sent
    /// and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<RefusedRequests>,
}

impl ActivityDay {
    /// An empty day, the one `at` falls on.
    #[must_use]
    pub fn of(at: Timestamp) -> Self {
        Self {
            day: utc_day(at),
            entries: Vec::new(),
            more: 0,
            refused: Vec::new(),
        }
    }

    /// `count` more requests to `to` refused for `why`, the last at `at`.
    pub fn refusing(&mut self, (to, why): (&str, Unadmitted), count: u64, at: Timestamp) {
        match self
            .refused
            .iter_mut()
            .find(|refusals| refusals.to == to && refusals.why == why)
        {
            Some(refusals) => {
                refusals.count = refusals.count.saturating_add(count);
                refusals.last = refusals.last.max(at);
            }
            None => self.refused.push(RefusedRequests {
                to: to.to_owned(),
                why,
                count,
                last: at,
            }),
        }
    }

    /// The most bytes a sealed record holds beside the day's own text: its
    /// seal and the names around them.
    pub const REST: usize = 4096;

    /// The bytes the day takes in a sealed record: its JSON, written as
    /// the text a seal holds, and [`ActivityDay::REST`].
    #[must_use]
    pub fn bytes(&self) -> usize {
        serde_json::to_string(self)
            .and_then(|json| serde_json::to_vec(&json))
            .map_or(usize::MAX, |sealed| sealed.len().saturating_add(Self::REST))
    }

    /// `entry` kept, or counted where the day keeps `most` already or would
    /// no longer fit a record of `room` bytes, where the store bounds them.
    pub fn record(&mut self, entry: Happened, most: usize, room: Option<usize>) {
        if self.entries.len() < most {
            self.entries.push(entry);
            if room.is_none_or(|room| self.bytes() <= room) {
                return;
            }
            self.entries.pop();
        }
        self.more = self.more.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
