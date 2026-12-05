//! A merge queue's settings, and the write credential a source or a queue
//! writes with (ADR-0068, ADR-0087).

use std::num::{NonZeroU8, NonZeroU64};

use jiff::SignedDuration;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{SecretRef, kind_name};

pub use chat::{ChatKey, ChatMark, ChatMarks, MOST_CHAT_MARKS, MOST_CHAT_PULLS};
pub use flight::{FLIGHT_LEASE, FLIGHT_RENEWED, Flight, FlightKey};
pub use left::{LeftKey, LeftRecord};
pub use owning::{Leaving, Own, Step, StepKind, Stepped, rerun};
pub use record::{
    CancelKey, GestureKey, GestureRecord, HandOff, HandedOff, Made, TakeOut, TakenOut,
};
pub use rule::{
    Checks, Facts, Labels, MOST_RULE_GLOB, MOST_RULE_GLOBS, MOST_RULE_NAME, Needs, Rule, RuleFile,
    ruled_by,
};
pub use ruled::{RuleMark, RuleMarks};
pub use verdict::{
    Check, CheckState, Heads, Left, Read, Verdict, failing, green, unvouched, verdict, vouched,
};

/// The label a pull request is queued by where `enter` is absent.
pub const ENTER_LABEL: &str = "herald:merge";

/// The most pull requests one queue's read takes in, oldest gesture
/// first.
pub const MOST_ENTERED: usize = 50;

/// How long herald waits for a head's checks where `wait` is absent.
pub const WAIT: SignedDuration = SignedDuration::from_hours(2);

/// How far apart a forge's stamps of a gesture and of a push may be where
/// `skew` is absent: a push stamped this close before a gesture counts as
/// after it.
pub const SKEW: SignedDuration = SignedDuration::from_secs(5);

/// How long herald's own queue pauses in all, at most, for the head of a
/// pull request it updated to move, where `update_wait` is absent.
pub const UPDATE_WAIT: SignedDuration = SignedDuration::from_secs(10);

/// The longest `update_wait` may be.
pub const UPDATE_WAIT_MOST: SignedDuration = SignedDuration::from_mins(1);

/// How long herald's own queue pauses before it reads the head of a pull
/// request it updated again, where the head has not moved yet.
pub const UPDATE_PAUSE: SignedDuration = SignedDuration::from_secs(2);

/// Which head a gesture vouches for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Vouches {
    /// The head the pull request had at the gesture's time on the forge,
    /// by the forge's own record of pushes to its branch.
    #[default]
    Gesture,
    /// The head herald first reads with the gesture standing: a push
    /// between the gesture and that read is vouched for as if the writer
    /// had seen it.
    Seen,
    /// The head herald first reads with the gesture standing, once one who
    /// holds the queue's least role approved that commit on the forge.
    Approved,
}

/// Whether a gesture vouches for the head herald's own update of the
/// branch made from the head it vouched for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "MergeUpdated")]
pub enum Updated {
    /// It does where the new head's parents are exactly the head the step
    /// was taken on and the base's head herald recorded with it, and the
    /// forge itself signed it; never after a rebase.
    Signed,
    /// It never does: the pull request leaves, and a new gesture queues it.
    Never,
    /// It does once one who holds the queue's least role approved the new
    /// head on the forge.
    Approved,
}

impl Updated {
    /// The setting as the config writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Signed => "signed",
            Self::Never => "never",
            Self::Approved => "approved",
        }
    }
}

/// Who runs a branch's queue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "MergeRuns")]
pub enum Runs {
    /// The forge's own merge queue or merge train.
    #[default]
    Forge,
    /// herald's own serial queue.
    Herald,
}

impl Runs {
    /// The setting as the config writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Forge => "forge",
            Self::Herald => "herald",
        }
    }
}

/// The gesture that queues a pull request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Enter {
    /// A label of this name added to the pull request.
    Label(String),
    /// A comment on the pull request whose whole body, trimmed, is this
    /// command.
    Comment(String),
    /// Where true, a chat user's press of Queue that herald records, made
    /// by a person the operator names, signed in at the forge (ADR-0098).
    Chat(bool),
    /// A rule herald judges each open pull request by, entering the head
    /// it holds for by a record it keeps (ADR-0124).
    Rule(#[schemars(with = "RuleFile")] Box<Rule>),
}

impl Default for Enter {
    fn default() -> Self {
        Self::Label(ENTER_LABEL.to_owned())
    }
}

impl Enter {
    /// What an entry it made says it entered by.
    #[must_use]
    pub fn entered_by(&self) -> EnteredBy {
        match self {
            Self::Label(_) => EnteredBy::Label,
            Self::Comment(_) => EnteredBy::Comment,
            Self::Chat(_) => EnteredBy::Chat,
            Self::Rule(rule) => EnteredBy::Rule(rule.name.clone()),
        }
    }
}

/// Which of a queue's gestures made a mark, or entered a pull request
/// (ADR-0078).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnteredBy {
    /// A label.
    Label,
    /// A comment.
    Comment,
    /// A chat press herald keeps.
    Chat,
    /// The rule of this name, by an entry herald keeps.
    Rule(String),
}

impl EnteredBy {
    /// As an event's `entered_by` writes it: `label`, `comment`, `chat` or
    /// `rule:<name>`.
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Self::Label => "label".to_owned(),
            Self::Comment => "comment".to_owned(),
            Self::Chat => "chat".to_owned(),
            Self::Rule(name) => ruled_by(name),
        }
    }

    /// Who keeps the gesture: the forge, or herald for a chat press or a
    /// rule's entry.
    #[must_use]
    pub const fn made(&self) -> Made {
        match self {
            Self::Label | Self::Comment => Made::Forge,
            Self::Chat => Made::Chat,
            Self::Rule(_) => Made::Rule,
        }
    }
}

/// The gestures that queue a pull request: one, or a list, any of which
/// queues it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enters(pub Vec<Enter>);

impl Default for Enters {
    fn default() -> Self {
        Self(vec![Enter::default()])
    }
}

impl JsonSchema for Enters {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "MergeEnters".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let one = generator.subschema_for::<Enter>();
        schemars::json_schema!({
            "description": "A gesture that queues a pull request, or a list of them, any of which queues it.",
            "anyOf": [one, { "type": "array", "items": one }]
        })
    }
}

impl<'de> Deserialize<'de> for Enters {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visiting;

        impl<'de> serde::de::Visitor<'de> for Visiting {
            type Value = Enters;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a gesture, or a list of gestures")
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(self, map: M) -> Result<Enters, M::Error> {
                Enter::deserialize(serde::de::value::MapAccessDeserializer::new(map))
                    .map(|enter| Enters(vec![enter]))
            }

            fn visit_seq<S: serde::de::SeqAccess<'de>>(
                self,
                mut seq: S,
            ) -> Result<Enters, S::Error> {
                let mut enters = Vec::new();
                while let Some(enter) = seq.next_element()? {
                    enters.push(enter);
                }
                Ok(Enters(enters))
            }
        }

        deserializer.deserialize_any(Visiting)
    }
}

/// How a queue merges a pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Method {
    /// A merge commit.
    Merge,
    /// One squashed commit.
    Squash,
    /// The commits rebased onto the base.
    Rebase,
    /// The base moved to the head, with no new commit.
    FastForward,
    /// The repository's one allowed method.
    Repository,
}

impl Method {
    /// The method as the config writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Squash => "squash",
            Self::Rebase => "rebase",
            Self::FastForward => "fast-forward",
            Self::Repository => "repository",
        }
    }

    /// Whether the commit it makes carries a message of herald's choosing.
    #[must_use]
    pub const fn messaged(self) -> bool {
        matches!(self, Self::Merge | Self::Squash)
    }
}

/// The commit message a merge is made with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Message {
    /// The forge's own for the method.
    #[default]
    Forge,
    /// The pull request's title and body.
    Pull,
}

/// Where a queue's steps are taken.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AppliedBy {
    /// By `herald merge-queue --apply`.
    #[default]
    Command,
    /// By the host that serves herald's endpoint, whichever it is: in each
    /// of its rounds, and as a webhook of the queue's source wakes it
    /// through the host's own deferral where it has one.
    Server,
    /// By a merge round on any host: `herald merge`, a host's timer,
    /// or `POST /herald/round/merge` carrying the round secret.
    Rounds,
}

impl AppliedBy {
    /// The setting as the config writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Server => "server",
            Self::Rounds => "rounds",
        }
    }
}

/// What becomes of a pull request herald handed to the forge's queue once
/// the person whose gesture it is no longer holds the queue's least role,
/// with no cancel herald carries out standing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum RoleLost {
    /// herald takes it out of the forge's queue on its next run.
    #[default]
    TakeOut,
    /// It stays in the forge's queue.
    Stay,
}

/// How a pull request's branch is brought up to date with its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Update {
    /// The base merged into the branch.
    Merge,
    /// The branch rebased onto the base.
    Rebase,
}

impl Update {
    /// The style as the config writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
        }
    }
}

/// The failed checks a queue re-runs before a pull request leaves.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Retries {
    /// The checks, by name, whose failed job is re-run.
    pub checks: Vec<String>,
    /// The most re-runs on one head.
    #[schemars(with = "NonZeroU8")]
    pub times: NonZeroU8,
}

/// A write credential, apart from the one a source reads with (ADR-0068).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Write {
    /// A token that may make the writes, other than the one the source
    /// reads with.
    pub token: Option<SecretRef>,
    /// The GitHub App the writes are made as, by the name of its
    /// `[github_apps.<name>]` table, in place of `token`: an App other
    /// than the one the source reads as, installed with the permissions
    /// its writes need alone.
    pub app: Option<String>,
    /// The id of the App's installation tokens are minted for; looked up
    /// on the owner, or on the repository, where absent.
    #[schemars(with = "Option<NonZeroU64>")]
    pub installation: Option<NonZeroU64>,
}

impl Write {
    /// Whether it names one token or one App, by an App's name.
    ///
    /// # Errors
    ///
    /// Where it names both or neither, an installation beside a token, or
    /// an App by what is no App's name.
    pub fn check(&self) -> Result<(), String> {
        match (&self.token, &self.app, self.installation) {
            (Some(_), Some(_), _) | (None, None, _) => {
                Err("a write credential is a token or a GitHub App, one of them; give write.token or write.app".to_owned())
            }
            (Some(_), None, Some(_)) => Err("write.installation names the App's installation a token is minted for; give write.app, or remove write.installation".to_owned()),
            (None, Some(app), _) if !kind_name(app) => Err(format!(
                "\"{app}\" is not an App's name; give the name of its [github_apps.<name>] table"
            )),
            _ => Ok(()),
        }
    }
}

mod chat;
mod flight;
mod left;
mod owning;
mod record;
mod rule;
mod ruled;
#[cfg(test)]
mod tests;
mod verdict;
