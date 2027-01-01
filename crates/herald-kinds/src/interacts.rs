use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use herald_core::status;
use herald_core::{
    AnswerButton, Answering, Asked, DestinationName, Markup, Place, Pressed, Room, SecretRef, Text,
};
use herald_ports::{Base, Boxed};
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::{DynHttp, Request, Response};
use lunarlight_secret::{DynSecrets, Secret, SecretError};
use lunarlight_webhook::Scheme;

use crate::{Itself, Session};

/// A destination that takes commands, with the secrets it needs resolved:
/// what every kind's commands are to the flows that answer them
/// (ADR-0016).
pub trait Interacts: fmt::Debug + Send + Sync + Itself {
    /// The base URL every answer it gives is sent to.
    fn api(&self) -> &str;

    /// What the `Http` its answers go through may reach: the origin of
    /// [`Self::api`], unless it signs in elsewhere first.
    fn reaches(&self) -> Base<'_> {
        Base::At(self.api())
    }

    /// `request`, one of its answers, as it is sent at `now` through
    /// `http`: as it was written, unless it carries a credential it signs
    /// in for first.
    ///
    /// # Errors
    ///
    /// Why it could not be made ready to send.
    fn authorised<'a>(
        &'a self,
        _http: &'a dyn DynHttp,
        request: Request,
        _now: Timestamp,
    ) -> Boxed<'a, Result<Request, String>> {
        Box::pin(std::future::ready(Ok(request)))
    }

    /// The base URL a session herald holds is opened at, where it holds one
    /// beside the answers it sends.
    fn sessions(&self) -> Option<&str> {
        None
    }

    /// How it answers, whatever carries the commands.
    fn answering(&self) -> Answering;

    /// The dialect its answers are written in, and the room each part of
    /// one fits.
    fn room(&self) -> (Markup, Room);

    /// The requests that answer the command `replying` names with `parts`,
    /// seen by the asker alone unless `public`; none where `replying` is of
    /// another kind.
    ///
    /// # Errors
    ///
    /// Why they could not be written.
    fn answered(
        &self,
        replying: &Replying,
        parts: &[Text],
        public: bool,
    ) -> Result<Vec<Request>, String>;

    /// The requests that answer the press `replying` names with `parts`
    /// and `button`, seen by the presser alone, where its answers carry a
    /// button; as [`Interacts::answered`] answers otherwise.
    ///
    /// # Errors
    ///
    /// Why they could not be written.
    fn answered_with(
        &self,
        replying: &Replying,
        parts: &[Text],
        _button: &AnswerButton,
    ) -> Result<Vec<Request>, String> {
        self.answered(replying, parts, false)
    }

    /// The requests reading what names the button of the press `replying`
    /// names, where the press carries none of its own: a Matrix `done`
    /// names herald's answer it replies to (ADR-0106); none where it
    /// carries its button.
    ///
    /// # Errors
    ///
    /// Why they could not be written.
    fn press_reads(&self, _replying: &Replying) -> Result<Vec<Request>, String> {
        Ok(Vec::new())
    }

    /// `pressed`, and where its answer goes, with the button `answers`,
    /// the answers to [`Self::press_reads`]'s requests in turn, name.
    ///
    /// # Errors
    ///
    /// Why they name no button, to say to the presser.
    fn press_read(
        &self,
        pressed: Pressed,
        replying: Replying,
        _answers: &[Response],
    ) -> Result<(Pressed, Replying), String> {
        Ok((pressed, replying))
    }

    /// Whether it took a request answering a command, or else why not.
    ///
    /// # Errors
    ///
    /// What it said.
    fn accepted(&self, response: &Response) -> Result<(), String>;

    /// The request saying `asked` is being worked, where it waits for that
    /// on a command `replying` names that no endpoint answered.
    fn deferred(&self, _replying: &Replying, _asked: &Asked) -> Option<Request> {
        None
    }

    /// The request saying a press `replying` names is being worked, for the
    /// presser alone, where it waits for that and no endpoint answered it.
    fn press_deferred(&self, _replying: &Replying) -> Option<Request> {
        None
    }

    /// The body of the reply that answers a press for the presser alone
    /// with `said` and the button it carries, where its destination answers
    /// presses in that reply.
    fn press_answer(&self, said: &str, _button: Option<&AnswerButton>) -> String {
        said.to_owned()
    }

    /// The scheme and secret a request to `endpoint` is verified with, where
    /// it takes requests there; else what is not set to take them.
    fn posted(&self, _endpoint: Endpoint) -> Option<Result<(Scheme<'static>, &str), &'static str>> {
        None
    }

    /// What the bearer token each request posted to its endpoint carries
    /// must hold, where its sender vouches for its requests by such a token
    /// rather than signing their bytes; such a request is verified by it
    /// alone, whatever [`Self::posted`] names.
    fn vouching(&self) -> Option<&Vouching> {
        None
    }

    /// What `post`, verified, says to the destination `destination`.
    fn read(&self, _destination: &DestinationName, _post: Post<'_>) -> Read {
        Read::Refused("herald reads no such request here".to_owned())
    }

    /// Whether it keeps subscriptions as roles it gives members, rather
    /// than in herald's store.
    fn gives_roles(&self) -> bool {
        false
    }

    /// The request giving `role` to `user` in `guild`, or taking it back
    /// unless `give`; none where an id is not written as its platform
    /// writes one.
    fn role(&self, _guild: &str, _user: &str, _role: &str, _give: bool) -> Option<Request> {
        None
    }

    /// The session it holds to carry commands, where it holds one.
    fn session(&self) -> Option<Box<dyn Session + '_>> {
        None
    }

    /// The request offering `projects` where `replying` names, to a member
    /// typing one in a session.
    fn complete(&self, _replying: &Replying, _projects: &[String]) -> Option<Request> {
        None
    }

    /// The answer offering `projects` to a member typing one.
    fn choices(&self, _projects: &[String]) -> String {
        String::new()
    }
}

/// Where herald takes requests carrying commands (ADR-0016).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endpoint {
    /// Commands posted one at a time, under `/interactions/`.
    Posted,
    /// Transactions a server pushes, under `/matrix/`.
    Pushed,
}

/// A request to an endpoint, verified: its method, its path after the
/// destination's name, and its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Post<'a> {
    /// The method.
    pub method: &'a str,
    /// The path's segments after the destination's name.
    pub path: &'a [&'a str],
    /// The body.
    pub body: &'a [u8],
    /// What the token it carried vouched for, where its destination's
    /// requests are verified by one.
    pub vouched: Option<&'a Vouched>,
}

/// What the bearer token each request posted to a destination's endpoint
/// carries must hold: a JSON Web Token its issuer signs with a key its
/// metadata document lists, endorsed for what herald takes, meant for herald
/// and valid now (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vouching {
    /// The namespace its requests' deliveries are admitted once under.
    pub name: &'static str,
    /// The `https` address of its issuer's metadata document, which names
    /// its key set.
    pub metadata: String,
    /// The issuer its tokens name.
    pub issuer: String,
    /// The audience its tokens name.
    pub audience: String,
    /// How far a token's times may lie from herald's clock.
    pub skew: SignedDuration,
    /// What the key signing a token must be endorsed for.
    pub endorsement: &'static str,
    /// The claims a token must carry, which its request is read with.
    pub claims: &'static [&'static str],
    /// The most bytes a request's body holds.
    pub body: usize,
    /// The most bytes its metadata and its key set are each read from.
    pub keys_most: usize,
    /// How long its keys are used once read.
    pub keys_for: SignedDuration,
    /// How long after its keys were last fetched, or tried, a token
    /// naming a key they lack has them fetched again.
    pub keys_retry: SignedDuration,
}

/// The claims a verified token carried that its request is read with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Vouched {
    /// Each claim, by name, as text.
    pub claims: Vec<(&'static str, String)>,
}

impl Vouched {
    /// The claim `name`, where the token carried it.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<&str> {
        self.claims
            .iter()
            .find(|(named, _)| *named == name)
            .map(|(_, claim)| claim.as_str())
    }
}

/// What herald answers a request at once, as JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The status.
    pub status: u16,
    /// The JSON body.
    pub body: String,
}

impl Said {
    /// `body`, answered `200 OK`.
    #[must_use]
    pub fn ok(body: impl Into<String>) -> Self {
        Self {
            status: status::OK,
            body: body.into(),
        }
    }
}

/// What a verified request to an endpoint says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// Commands and presses, each answered where its replying says, and
    /// `answer` said at once.
    Asked {
        /// Each command and where its answer goes.
        asked: Vec<(Asked, Replying)>,
        /// Each press of a button that acts and where its answer goes,
        /// where the request carries presses beside commands: a Matrix
        /// transaction (ADR-0106).
        pressed: Vec<(Box<Pressed>, Replying)>,
        /// What is said at once.
        answer: Said,
    },
    /// A member typing a project at `place`, to be offered the projects
    /// announced there that start with `typed`.
    Completing {
        /// Where it is typed.
        place: Place,
        /// What is typed so far.
        typed: String,
    },
    /// A press of a button that acts, answered where `replying` says, and
    /// `answer` said at once (ADR-0098).
    Pressed {
        /// The press.
        pressed: Box<Pressed>,
        /// Where its answer goes.
        replying: Replying,
        /// What is said at once.
        answer: Said,
    },
    /// A press of a button that acts, answered for the presser alone in
    /// the reply to the request that carried it (ADR-0098).
    PressedAtOnce {
        /// The press.
        pressed: Box<Pressed>,
    },
    /// What is said at once, and nothing more.
    Said(Said),
    /// Admitted under `delivery` before `then` is answered; a delivery
    /// seen before is answered `replayed`.
    Delivered {
        /// The delivery's id, as the destination names it.
        delivery: String,
        /// What a replay is answered.
        replayed: Said,
        /// What the request says, once admitted.
        then: Box<Read>,
    },
    /// A request of a kind herald does not answer, refused as it says.
    Refused(String),
    /// A request whose body says what the token it carried does not vouch
    /// for, refused as unauthorised, why.
    Unvouched(String),
    /// A request that could not be read, why; its delivery is released.
    Unread(String),
}

/// The secret `named` names, read through `secrets`, where it names one.
///
/// # Errors
///
/// Where the secret it names cannot be read.
pub async fn optional(
    secrets: &dyn DynSecrets,
    named: Option<&SecretRef>,
) -> Result<Option<Secret<String>>, SecretError> {
    match named {
        Some(named) => secrets.get_boxed(&named.secret).await.map(Some),
        None => Ok(None),
    }
}

/// A destination that takes commands, of any kind.
#[derive(Clone)]
pub struct Interacted(Arc<dyn Interacts>);

impl Interacted {
    /// `interacting`, taking commands.
    #[must_use]
    pub fn new(interacting: impl Interacts) -> Self {
        Self(Arc::new(interacting))
    }

    /// It as its own kind, where it is a `T`.
    #[must_use]
    pub fn of<T: Interacts>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref()
    }
}

impl Deref for Interacted {
    type Target = dyn Interacts;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

impl fmt::Debug for Interacted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl PartialEq for Interacted {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(other.0.as_any())
    }
}

impl Eq for Interacted {}

/// What a kind keeps of where an answer goes: compared and shown as itself.
trait Kept: fmt::Debug + Send + Sync + Itself {}

impl<T: fmt::Debug + Send + Sync + Itself> Kept for T {}

/// Where an answer to a command goes, as the command's kind writes it.
#[derive(Clone)]
pub struct Replying(Arc<dyn Kept>);

impl Replying {
    /// `replying`, as a kind writes where its answers go.
    #[must_use]
    pub fn new<T: fmt::Debug + PartialEq + Send + Sync + 'static>(replying: T) -> Self {
        Self(Arc::new(replying))
    }

    /// Where the answer goes, as its own kind writes it, where it is a `T`.
    #[must_use]
    pub fn of<T: 'static>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref()
    }
}

impl fmt::Debug for Replying {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl PartialEq for Replying {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(other.0.as_any())
    }
}

impl Eq for Replying {}

#[cfg(test)]
mod tests;
