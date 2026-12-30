use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use herald_core::{ActLine, Answering, Delivery, Profile, SecretRef, Symbols, WaitOptions, Waits};
use herald_ports::Boxed;
use lunarlight_secret::{DynSecrets, Secret, SecretError};
use lunarlight_socket::Dial;

use crate::setup::Setup;
use crate::{Feeding, Interacted, Itself, Peered, Placed, Pushing, Reached};

/// Why a route's posts are not read back, where nothing else says why.
pub const UNREAD: &str = "a webhook cannot read back its posts";

/// One destination's table in `herald.toml`, read: what every kind of
/// destination's options are to the config and the flows that read it.
pub trait DestinationConfig: fmt::Debug + Send + Sync + Itself {
    /// The kind's name, as `[destinations.<name>] kind` writes it.
    fn kind(&self) -> &'static str;

    /// The characters its posts write where its markup has none, where the
    /// config sets them.
    fn symbols_written(&self) -> Option<Symbols>;

    /// How it is set up to take commands, where it takes them.
    fn setup(&self) -> Option<Box<dyn Setup + '_>> {
        None
    }

    /// The characters its posts write where its markup has none.
    fn symbols(&self) -> Symbols {
        self.symbols_written().unwrap_or_default()
    }

    /// The waits its config sets, each still to be checked.
    fn waits_written(&self) -> Option<WaitOptions>;

    /// How long its platform has it wait where it names no wait.
    fn platform_waits(&self) -> Waits {
        Waits::DEFAULT
    }

    /// How long it waits before sending again where its platform names no
    /// wait: the config's, else the platform's own.
    fn waits(&self) -> Waits {
        Waits::of(self.waits_written(), self.platform_waits())
    }

    /// The secret it reaches its platform with.
    fn credential(&self) -> Option<&SecretRef>;

    /// The secret holding an incoming webhook's URL, where that is what it
    /// reaches its platform with.
    fn webhook(&self) -> Option<&SecretRef> {
        None
    }

    /// Every secret it names.
    fn secret_refs(&self) -> Vec<&SecretRef>;

    /// The secrets it reads beside its credential whenever it is reached,
    /// in the order [`Self::reach_reading`] is handed them.
    fn reads(&self) -> Vec<&SecretRef> {
        Vec::new()
    }

    /// What doctor says of it whatever it finds: what its settings expose
    /// that herald cannot check, each a sentence after its name.
    fn notes(&self) -> Vec<String> {
        Vec::new()
    }

    /// How it answers commands, where it takes any.
    fn answering(&self) -> Option<Answering> {
        None
    }

    /// The workspace the buttons that act on its posts are pressed in, a
    /// Slack team, a Discord server or a Microsoft Entra tenant, or the
    /// homeserver a Matrix command that acts is given on, where it takes
    /// such presses (ADR-0098, ADR-0106).
    ///
    /// # Errors
    ///
    /// What it lacks to take them.
    fn workspace(&self) -> Result<String, String> {
        Err(format!(
            "a {} destination posts no button that acts",
            self.kind()
        ))
    }

    /// Whether `id` names a person on it, so a route mentioning one person
    /// by an attribute of its event names them by `id`: a user it
    /// mentions, or an address it mails (ADR-0115).
    ///
    /// # Errors
    ///
    /// Why `id` names no one it can name in a post.
    fn person(&self, _id: &str) -> Result<(), String> {
        Err(format!(
            "a {} destination names no one person in a post",
            self.kind()
        ))
    }

    /// Whether the buttons that act on its posts open the platform's own
    /// confirm dialog (ADR-0105).
    fn confirms(&self) -> bool {
        false
    }

    /// Where a route placed as `placed` may tell a press's step, the first
    /// where its `act_line` is absent (ADR-0108).
    fn lines(&self, _placed: &Placed) -> &'static [ActLine] {
        &[ActLine::Thread, ActLine::None]
    }

    /// Whether a press names its offer by the post it is given on, its
    /// platform carrying no button that could name one, as a Matrix
    /// command does (ADR-0106 decision 3).
    fn offers_by_post(&self) -> bool {
        false
    }

    /// How the commands it takes reach herald, where it takes any
    /// (ADR-0016).
    fn carried(&self) -> Option<Carried> {
        None
    }

    /// Why a route's posts through it are not read back, where its profile
    /// says they are not.
    fn unread_why(&self) -> &'static str {
        UNREAD
    }

    /// Whether it is one of herald's own actors: its followers are kept, its
    /// notes served, and its credential is the key it signs with.
    fn acts(&self) -> bool {
        false
    }

    /// The domain its actors are served on, where it is one of herald's own
    /// actors.
    fn actor_domain(&self) -> Option<&str> {
        None
    }

    /// What its feed lists, where it is a feed of herald's own: its
    /// envelopes are proved by the instance's newest key, which stands for
    /// its credential.
    fn feeding(&self) -> Option<Feeding> {
        None
    }

    /// It, its feed keeping at most `keep` envelopes as its store's records
    /// hold, where it is a feed whose options name no bound.
    fn fitted(&self, _keep: usize) -> Option<Destination> {
        None
    }

    /// Where it pushes, where it pushes each event to a peer: its envelopes
    /// are proved, and its requests signed, by the instance's newest key,
    /// which stands for its credential.
    fn pushing(&self) -> Option<Pushing<'_>> {
        None
    }

    /// It, pushing to the peer `peered`, where it pushes to a peer.
    fn peered(&self, _peered: Peered) -> Option<Destination> {
        None
    }

    /// The domains its sessions connect under, where it holds any open
    /// (ADR-0016).
    fn session_domains(&self) -> Vec<&str> {
        vec![]
    }

    /// The host and port it connects to and how each connection opens,
    /// where it sends over a connection of its own and so needs its host to
    /// offer `Streams` (ADR-0094).
    fn streams_to(&self) -> Option<Dial> {
        None
    }

    /// What a route placed as `placed` can do through it, as it is reached
    /// and, where a bot could do more, as a bot: where `placed` are options
    /// of its kind.
    fn profile(&self, placed: &Placed) -> Option<(Profile, Option<Profile>)>;

    /// Why a route placed as `placed` and delivering as `delivery` posts
    /// where anyone may read it, whatever the route says of its place; none
    /// where its place may be private. Every kind decides it (ADR-0067).
    fn public(&self, placed: &Placed, delivery: &Delivery) -> Option<&'static str>;

    /// How herald learns who may read the place a route placed as `placed`
    /// posts to, before each run's first advisories section is sent
    /// there. Every kind decides it (ADR-0067).
    fn checking(&self, placed: &Placed) -> Checking;

    /// A route's own options for it, as [`crate::Placement::written`] wrote
    /// them, read back and checked as a route's are at load: where a living
    /// post it was sent is, so herald can edit it after the route is gone;
    /// none where they do not read or the kind's check refuses them, as the
    /// record comes from the store (ADR-0067).
    fn recalled(&self, _written: &str) -> Option<Placed> {
        None
    }

    /// It, reached for a route placed as `placed` with its credential
    /// `secret` and herald's own `base` URL: where `placed` are options of
    /// its kind.
    fn reach(&self, placed: &Placed, base: &str, secret: Secret<String>) -> Option<Reached>;

    /// It, reached as [`Self::reach`] reaches it, with each secret
    /// [`Self::reads`] names read, in its order, as `read`.
    fn reach_reading(
        &self,
        placed: &Placed,
        base: &str,
        (secret, read): (Secret<String>, Vec<Secret<String>>),
    ) -> Option<Reached> {
        drop(read);
        self.reach(placed, base, secret)
    }

    /// How it takes commands, reached with `credential` and its other
    /// secrets read through `secrets`, where it takes any.
    fn interacts<'a>(
        &'a self,
        _credential: &'a Secret<String>,
        _secrets: &'a dyn DynSecrets,
    ) -> Boxed<'a, Result<Option<Interacted>, SecretError>> {
        Box::pin(std::future::ready(Ok(None)))
    }
}

/// How herald learns who may read the place a route posts to, before each
/// run's first advisories section is sent there (ADR-0067).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checking {
    /// It asks the destination what `asks` says, by `requests` requests.
    Asked {
        /// What it asks, and what the credential needs to be answered.
        asks: &'static str,
        /// How many requests it takes.
        requests: usize,
    },
    /// It cannot ask, for the reason given, which says how to make it
    /// checkable: a route there is withheld a section unless it says
    /// `vouch_unchecked = true`.
    Unchecked(&'static str),
    /// Its kind is never sent a section.
    Unadvised,
}

impl Checking {
    /// Why herald cannot ask who may read the place, where it cannot.
    #[must_use]
    pub const fn unchecked(self) -> Option<&'static str> {
        match self {
            Self::Unchecked(why) => Some(why),
            Self::Asked { .. } | Self::Unadvised => None,
        }
    }
}

/// How a destination's commands reach herald (ADR-0016).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    /// Whether they are posted to herald's endpoint, or else carried over a
    /// session herald holds open.
    pub posted: bool,
    /// What carries them, as a sentence names it.
    pub what: &'static str,
    /// The session that would carry them instead, and how to choose it,
    /// where one would.
    pub session: Option<&'static str>,
}

/// A destination's options, of any kind.
#[derive(Clone)]
pub struct Destination(Arc<dyn DestinationConfig>);

impl Destination {
    /// `options`, as a destination.
    #[must_use]
    pub fn new(options: impl DestinationConfig) -> Self {
        Self(Arc::new(options))
    }

    /// The options as their own kind's, where they are a `T`.
    #[must_use]
    pub fn of<T: DestinationConfig>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref()
    }
}

impl Deref for Destination {
    type Target = dyn DestinationConfig;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

impl fmt::Debug for Destination {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl PartialEq for Destination {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(other.0.as_any())
    }
}

impl Eq for Destination {}

#[cfg(test)]
mod tests;
