use std::fmt;
use std::future::Future;
use std::time::Duration;

use herald_core::{Sent, Waits, status};
use jiff::SignedDuration;
use lunarlight_http::{Http, HttpError, Method, Request, Response, UnansweredKind};
use lunarlight_secret::{Secret, SecretText};
use zeroize::Zeroize as _;

use crate::outbound::Outbound;

/// A request with no headers and no body, reading as much of its
/// response's body as herald lets any request read, which each connection
/// narrows to its config's `body`.
#[must_use]
pub fn request(method: Method, url: SecretText) -> Request {
    Request::new(method, url).at_most(Outbound::BODY_MOST)
}

/// `wait` as herald measures a wait; none where it is too long to measure.
#[must_use]
pub fn signed(wait: Duration) -> Option<SignedDuration> {
    SignedDuration::try_from(wait).ok()
}

/// What herald asks of a request beside what Lunarlight's offers.
pub trait Asking {
    /// The request carrying `token` as its bearer token, whatever it holds:
    /// a token no header carries leaves the request unsendable, as
    /// [`Request::unsendable`] says.
    #[must_use]
    fn bearing(self, token: Secret<String>) -> Self;

    /// Its body as a dry run shows it: in full, or by its length alone
    /// where it is sealed; none where it has no body.
    fn shown_body(&self) -> Option<String>;

    /// The request as a dry run shows it: as its `Display` shows it, with
    /// its body as [`Asking::shown_body`] shows it.
    fn shown(&self) -> String;

    /// Why herald's own connections do not send it: it is unsendable, as
    /// [`Request::unsendable`] says, or it is held to the addresses it may
    /// connect to, which they do not hold it to.
    fn unsent(&self) -> Option<HttpError>;
}

/// Why a request held to the addresses it may connect to is not sent.
pub const ADDRESSED: &str =
    "it is held to the addresses it may connect to, which herald's connections do not hold it to";

impl Asking for Request {
    fn bearing(self, token: Secret<String>) -> Self {
        self.header(
            "Authorization",
            SecretText::plain("Bearer ").and_secret(token),
        )
    }

    fn shown_body(&self) -> Option<String> {
        if self.sealed {
            Some(format!("«sealed: {} bytes»", self.body.len()))
        } else if self.body.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&self.body).into_owned())
        }
    }

    fn shown(&self) -> String {
        let headers = self
            .headers
            .iter()
            .map(|(name, value)| format!("\n{name}: {value}"));
        let body = self.shown_body().map(|body| format!("\n\n{body}"));
        std::iter::once(format!("{} {}", self.method, self.url))
            .chain(headers)
            .chain(body)
            .collect()
    }

    fn unsent(&self) -> Option<HttpError> {
        self.unsendable().or_else(|| {
            self.addresses
                .is_some()
                .then(|| HttpError::new(UnansweredKind::Unsendable, &self.url, ADDRESSED))
        })
    }
}

/// What herald reads of a response beside what Lunarlight's offers.
pub trait Answered {
    /// Its body; empty where it is longer than its request read, which
    /// [`Answering::answer`] refuses first.
    fn whole(&self) -> &[u8];

    /// Its headers in the order received, each value as written.
    fn fields(&self) -> Vec<(String, String)>;

    /// Its body zeroed and emptied, where it held a secret now read.
    fn wipe(&mut self);

    /// Whether its `Content-Type` names JSON, its parameters aside.
    fn is_json(&self) -> bool;

    /// Whether the status refuses the request's credential: `401`, as it is
    /// not taken, or `403`, as it may not do what the request asks.
    fn refuses_credential(&self) -> bool;

    /// How long its `Retry-After` asks to wait, as herald measures a wait.
    fn waited(&self) -> Option<SignedDuration>;

    /// How long to wait before asking again, where its status asks for a
    /// wait: the one `named` in its body, else its `Retry-After`, else the
    /// one `waits` gives.
    fn wait(&self, waits: Waits, named: Option<SignedDuration>) -> Option<SignedDuration>;

    /// What it means where it did not succeed: a wait, as
    /// [`Answered::wait`] reads one, or else `who` refusing it with what it
    /// `said`.
    fn failure(
        &self,
        waits: Waits,
        named: Option<SignedDuration>,
        who: &str,
        said: impl FnOnce() -> String,
    ) -> Option<Sent>;

    /// Whether `who` took a request it answered with this, or else why
    /// not: what it said, and the wait it asked for, the one `named` in its
    /// body or else its `Retry-After`.
    ///
    /// # Errors
    ///
    /// Where it did not succeed.
    fn accepted(
        &self,
        named: Option<SignedDuration>,
        who: &str,
        said: impl FnOnce() -> String,
    ) -> Result<(), String>;
}

impl Answered for Response {
    fn whole(&self) -> &[u8] {
        self.body.as_deref().unwrap_or_default()
    }

    fn fields(&self) -> Vec<(String, String)> {
        self.headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .collect()
    }

    fn wipe(&mut self) {
        if let Some(body) = &mut self.body {
            body.zeroize();
        }
    }

    fn is_json(&self) -> bool {
        self.headers.get("content-type").is_some_and(|value| {
            value
                .expose()
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .eq_ignore_ascii_case(herald_core::media::JSON)
        })
    }

    fn refuses_credential(&self) -> bool {
        matches!(self.status, status::UNAUTHORIZED | status::FORBIDDEN)
    }

    fn waited(&self) -> Option<SignedDuration> {
        self.retry_after().and_then(signed)
    }

    fn wait(&self, waits: Waits, named: Option<SignedDuration>) -> Option<SignedDuration> {
        waits.after(self.status, named.or_else(|| self.waited()))
    }

    fn failure(
        &self,
        waits: Waits,
        named: Option<SignedDuration>,
        who: &str,
        said: impl FnOnce() -> String,
    ) -> Option<Sent> {
        if let Some(wait) = self.wait(waits, named) {
            return Some(Sent::RetryAfter(wait));
        }
        (!self.succeeded())
            .then(|| Sent::Refused(remedied(self.status, refused(self.status, who, &said()))))
    }

    fn accepted(
        &self,
        named: Option<SignedDuration>,
        who: &str,
        said: impl FnOnce() -> String,
    ) -> Result<(), String> {
        if self.succeeded() {
            return Ok(());
        }
        let refused = refused(self.status, who, &said());
        let waited = match named.or_else(|| self.waited()) {
            Some(wait) => format!("{refused}, and asked to wait {wait:#}"),
            None => refused,
        };
        Err(remedied(self.status, waited))
    }
}

/// `who` refusing a request with `status`, and what it `said`.
fn refused(status: u16, who: &str, said: &str) -> String {
    match said.trim() {
        "" => format!("{who} refused it with {status}"),
        said => format!("{who} refused it with {status}: {said}"),
    }
}

/// `refused`, with what may be done about `status` where there is a
/// remedy for it.
fn remedied(status: u16, refused: String) -> String {
    match status::remedy(status) {
        Some(remedy) => format!("{refused}; {remedy}"),
        None => refused,
    }
}

/// Why a request, or a write or a read on a connection, that took longer
/// than it may came to nothing.
pub const LATE: &str = "it took longer than it may";

/// Why a request to, or a connection with, a host no destination's
/// connections go to is refused.
pub const OUT_OF_REACH: &str = "it is not a host this destination may reach";

/// `url`'s refusal, as a host no destination's connections go to.
#[must_use]
pub fn out_of_reach(url: &SecretText) -> HttpError {
    HttpError::new(UnansweredKind::Refused, url, OUT_OF_REACH)
}

/// Why a request came to no answer herald reads: nothing answered it, or
/// its answer's body is longer than the request reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// Nothing answered.
    Unanswered(HttpError),
    /// The response's body is larger than the request reads, so none of it
    /// is held.
    Larger {
        /// The most bytes the request reads.
        most: usize,
        /// The response's status code.
        status: u16,
    },
}

impl Unread {
    /// Whether the request provably never left, as
    /// [`UnansweredKind::unsent`] says.
    #[must_use]
    pub const fn unsent(&self) -> bool {
        match self {
            Self::Unanswered(error) => error.unanswered().unsent(),
            Self::Larger { .. } => false,
        }
    }
}

impl From<HttpError> for Unread {
    fn from(error: HttpError) -> Self {
        Self::Unanswered(error)
    }
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unanswered(error) => error.fmt(f),
            Self::Larger { most, .. } => write!(f, "the response is larger than {most} bytes"),
        }
    }
}

impl std::error::Error for Unread {}

/// `response`, to a request that reads at most `most` bytes of its body,
/// where it holds its body whole.
///
/// # Errors
///
/// [`Unread::Larger`] where its body is longer than the request reads.
pub fn whole(response: Response, most: usize) -> Result<Response, Unread> {
    match response.body {
        Some(_) => Ok(response),
        None => Err(Unread::Larger {
            most,
            status: response.status,
        }),
    }
}

/// Sending a request and holding its answer whole, as herald reads every
/// answer.
pub trait Answering: Http {
    /// The response to `request`, its body whole.
    ///
    /// # Errors
    ///
    /// [`Unread::Unanswered`] where nothing answered, and
    /// [`Unread::Larger`] where its body is longer than the request reads.
    fn answer(&self, request: Request) -> impl Future<Output = Result<Response, Unread>> + Send;
}

impl<H: Http + ?Sized> Answering for H {
    fn answer(&self, request: Request) -> impl Future<Output = Result<Response, Unread>> + Send {
        let most = request.reads();
        let sent = self.send(request);
        async move { whole(sent.await?, most) }
    }
}

/// What one connection may reach (ADR-0007).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Base<'a> {
    /// The origin of one base URL.
    At(&'a str),
    /// The origins of several base URLs, as a source that lists what it
    /// polls at one and polls at another reaches.
    Among(&'a [String]),
    /// Any public address, as an ActivityPub actor's deliveries to its
    /// followers' inboxes reach.
    Public,
}

impl Base<'_> {
    /// The base URLs whose origins it reaches; none where it reaches any
    /// public address.
    #[must_use]
    pub fn bases(self) -> Option<Vec<String>> {
        match self {
            Self::At(url) => Some(vec![url.to_owned()]),
            Self::Among(urls) => Some(urls.to_vec()),
            Self::Public => None,
        }
    }
}

impl fmt::Display for Base<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::At(url) => f.write_str(url),
            Self::Among(urls) => f.write_str(&urls.join(", ")),
            Self::Public => f.write_str("every public address"),
        }
    }
}

#[cfg(test)]
mod tests;
