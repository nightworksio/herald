//! The buttons a route offers on its posts that act on the forge, and the
//! offer each press names: bound to its post, its workspace and its
//! expiry, never naming a target itself (ADR-0098).

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::event::Event;
use crate::interact::Place;
use crate::kind::{Attribute, COMMIT, Kind, NUMBER, PULL_LINK};
use crate::route::DestinationName;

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
    /// Opens the pull request's review page for the presser.
    Review,
}

impl Verb {
    /// Every verb.
    pub const ALL: [Self; 1] = [Self::Review];

    /// The verb as a config and a button's id write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Review => "review",
        }
    }

    /// The phrase labelling its button.
    #[must_use]
    pub const fn label(self) -> crate::Phrase {
        match self {
            Self::Review => crate::Phrase::ReviewButton,
        }
    }

    /// The verb `name` writes.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|verb| verb.name() == name)
    }
}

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

/// A button a post carries: its verb and the offer it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// What it does.
    pub verb: Verb,
    /// The offer it names.
    pub id: OfferId,
}

impl Offered {
    /// The button's id: `herald:<verb>:<offer id>`.
    #[must_use]
    pub fn button(&self) -> String {
        format!("{BUTTON}{}:{}", self.verb.name(), self.id)
    }

    /// The button `id` names, where it is one of herald's offers.
    #[must_use]
    pub fn pressed(id: &str) -> Option<Self> {
        let (verb, offer) = id.strip_prefix(BUTTON)?.split_once(':')?;
        Some(Self {
            verb: Verb::named(verb)?,
            id: OfferId::parse(offer)?,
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
}

impl Target {
    /// The pull request `event` names, where it names one on a forge whose
    /// review page herald knows: GitHub's and Forgejo's "Files changed",
    /// GitLab's merge request page, where Approve is.
    #[must_use]
    pub fn of(event: &Event) -> Option<Self> {
        let origin = event.origin()?;
        let pull = event.links().get(PULL_LINK)?;
        let page = match origin.forge.as_str() {
            "github" | "forgejo" => format!("{pull}/files"),
            "gitlab" => pull.clone(),
            _ => return None,
        };
        let Some(Attribute::Number(number)) = event.attribute(NUMBER) else {
            return None;
        };
        let head = match event.attribute(COMMIT) {
            Some(Attribute::Text(commit)) if event.kind() == &Kind::PULL_REQUEST => {
                Some(commit.clone())
            }
            _ => None,
        };
        Some(Self {
            host: origin.host.clone(),
            repository: origin.repository.clone(),
            number: number.as_u64()?,
            head,
            page,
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
    /// When it was first pressed, where it was.
    pub pressed: Option<Timestamp>,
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
    pub offered: Offered,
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
    /// The press was made on another post.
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
    /// Why `pressed` at `now` does not reach it, where it does not.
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
        if pressed.message != self.message || !pressed.place.is(&self.channel) {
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
