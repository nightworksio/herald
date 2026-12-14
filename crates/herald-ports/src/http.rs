use std::fmt;
use std::future::Future;

use herald_core::status;
use herald_core::{Sent, Waits};
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::{HeaderKind, Headers};
use zeroize::Zeroize as _;

use crate::outbound::Outbound;
use lunarlight_secret::{Secret, SecretText, Segment};

/// An HTTP method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `GET`.
    Get,
    /// `POST`.
    Post,
    /// `PUT`.
    Put,
    /// `PATCH`.
    Patch,
    /// `DELETE`.
    Delete,
}

impl Method {
    /// The method as HTTP spells it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

/// One request, as a value. Its URL and header values may carry secrets, which
/// its `Display` redacts, and a sealed body is never shown.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// The method.
    pub method: Method,
    /// The URL.
    pub url: SecretText,
    /// The headers, in order.
    pub headers: Vec<(String, SecretText)>,
    /// The body.
    pub body: Vec<u8>,
    /// The most bytes of its response's body that are read.
    pub most: usize,
    /// Whether the body carries a secret, so it is shown by its length
    /// alone, even in a dry run.
    pub sealed: bool,
    /// Whether sending it again changes nothing a first sending did not, so
    /// it may be sent again where it failed in a way that may pass, though
    /// its method is not `GET` (ADR-0125).
    pub repeatable: bool,
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("url", &self.url.redacted())
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(|(name, value)| (name, value.redacted()))
                    .collect::<Vec<_>>(),
            )
            .field("body", &format_args!("{} bytes", self.body.len()))
            .field("most", &self.most)
            .field("sealed", &self.sealed)
            .field("repeatable", &self.repeatable)
            .finish()
    }
}

impl Request {
    /// A request with no headers and no body.
    #[must_use]
    pub fn new(method: Method, url: SecretText) -> Self {
        Self {
            method,
            url,
            headers: Vec::new(),
            body: Vec::new(),
            most: Outbound::BODY_MOST,
            sealed: false,
            repeatable: false,
        }
    }

    /// The request, said to change nothing when sent again, as a GraphQL
    /// query does (ADR-0125).
    #[must_use]
    pub const fn repeatable(mut self) -> Self {
        self.repeatable = true;
        self
    }

    /// Whether it may be sent again where it failed in a way that may pass:
    /// a `GET`, or one said to be repeatable (ADR-0125).
    #[must_use]
    pub const fn repeats(&self) -> bool {
        matches!(self.method, Method::Get) || self.repeatable
    }

    /// The request with the header `name` set to `value`.
    #[must_use]
    pub fn header(mut self, name: impl Into<String>, value: SecretText) -> Self {
        self.headers.push((name.into(), value));
        self
    }

    /// The request with the header `name` set to `value` alone, in place of
    /// any value it held, the name's case aside.
    #[must_use]
    pub fn replacing(mut self, name: &str, value: SecretText) -> Self {
        self.headers
            .retain(|(held, _)| !held.eq_ignore_ascii_case(name));
        self.header(name, value)
    }

    /// The request, asked only where the resource changed since `etag` and
    /// `last_modified`, each where given and a header carries it as it is
    /// written. One holding a byte past ASCII is not echoed, as a client
    /// may have read it with a byte it could not read replaced, so the
    /// request asks without it.
    #[must_use]
    pub fn conditional(self, etag: Option<&str>, last_modified: Option<&str>) -> Self {
        self.echoing("If-None-Match", etag)
            .echoing("If-Modified-Since", last_modified)
    }

    /// The request with the header `name` set to `value`, where it is given
    /// and a header carries it as it is written.
    fn echoing(self, name: &str, value: Option<&str>) -> Self {
        match value.filter(|value| Headers::unwritable(name, value).is_none()) {
            Some(value) => self.header(name, SecretText::plain(value)),
            None => self,
        }
    }

    /// Why no client sends the request as it is written, naming the secret
    /// at fault: a secret a header carries that holds a byte past ASCII, a
    /// control byte other than a tab, or a space or a tab at either end.
    /// None where a header carries each.
    #[must_use]
    pub fn unsendable(&self) -> Option<HttpError> {
        self.headers.iter().find_map(|(name, value)| {
            value.segments().iter().find_map(|segment| match segment {
                Segment::Secret(secret) => uncarried(name, secret),
                Segment::Plain(_) => None,
            })
        })
    }

    /// The request carrying `token` as its bearer token.
    #[must_use]
    pub fn bearer(self, token: Secret<String>) -> Self {
        self.header(
            "Authorization",
            SecretText::plain("Bearer ").and_secret(token),
        )
    }

    /// The request asking for a body of the type `kind`, by its `Accept`.
    #[must_use]
    pub fn accepting(self, kind: &str) -> Self {
        self.header("Accept", SecretText::plain(kind))
    }

    /// The request identified as herald's, by its `User-Agent`.
    #[must_use]
    pub fn identified(self) -> Self {
        self.header("User-Agent", SecretText::plain(USER_AGENT))
    }

    /// The request with `body`.
    #[must_use]
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// The request with `body`, which carries a secret: it is sent as it
    /// is, and shown by its length alone.
    #[must_use]
    pub fn sealed_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self.sealed = true;
        self
    }

    /// The request reading at most `bytes` of its response's body, and
    /// none of a response that says it is longer.
    #[must_use]
    pub fn at_most(mut self, bytes: usize) -> Self {
        self.most = bytes.min(Outbound::BODY_MOST);
        self
    }

    /// The request reading no more than `body` bytes of its response's
    /// body, nor more than it already reads.
    #[must_use]
    pub fn within(mut self, body: usize) -> Self {
        self.most = self.most.min(body);
        self
    }
}

impl Request {
    fn head(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.method.as_str(), self.url.redacted())?;
        for (name, value) in &self.headers {
            write!(f, "\n{name}: {}", value.redacted())?;
        }
        Ok(())
    }

    /// The request as [`fmt::Display`] shows it, with its body in full in
    /// place of its length: for a dry run, which shows what would be sent.
    #[must_use]
    pub fn with_body(&self) -> WithBody<'_> {
        WithBody(self)
    }

    /// Its body as a dry run shows it: in full, or by its length alone
    /// where it is sealed; none where it has no body.
    #[must_use]
    pub fn shown_body(&self) -> Option<String> {
        if self.sealed {
            Some(format!("«sealed: {} bytes»", self.body.len()))
        } else if self.body.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&self.body).into_owned())
        }
    }
}

/// A request shown with its body in full, its secrets still redacted.
#[derive(Debug)]
pub struct WithBody<'r>(&'r Request);

impl fmt::Display for WithBody<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.head(f)?;
        if let Some(body) = self.0.shown_body() {
            write!(f, "\n\n{body}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.head(f)?;
        if !self.body.is_empty() {
            write!(f, "\n\n{} bytes", self.body.len())?;
        }
        Ok(())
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

/// The `User-Agent` every request herald sends carries: herald, its version
/// and its repository (ADR-0003).
pub const USER_AGENT: &str = concat!(
    "herald/",
    herald_core::version!(),
    " (+",
    herald_core::repository!(),
    ")"
);

/// One response, as a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// The status code.
    pub status: u16,
    /// The headers, in order.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Response {
    /// Its body zeroed and emptied, where it held a secret now read.
    pub fn wipe(&mut self) {
        self.body.zeroize();
    }

    /// The first value of the header `name`, matched without regard to case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Whether its `Content-Type` names JSON, its parameters aside.
    #[must_use]
    pub fn is_json(&self) -> bool {
        self.header("content-type").is_some_and(|value| {
            value
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .eq_ignore_ascii_case(herald_core::media::JSON)
        })
    }

    /// Whether the status is a success, `2xx`.
    #[must_use]
    pub fn succeeded(&self) -> bool {
        status::succeeded(self.status)
    }

    /// Whether the status refuses the request's credential: `401`, as it is
    /// not taken, or `403`, as it may not do what the request asks.
    #[must_use]
    pub fn refuses_credential(&self) -> bool {
        matches!(self.status, status::UNAUTHORIZED | status::FORBIDDEN)
    }

    /// When the response was sent, as its `Date` names it.
    #[must_use]
    pub fn date(&self) -> Option<Timestamp> {
        http_date(self.header("date")?)
    }

    /// How long its `Retry-After` asks to wait: the seconds it names, or the
    /// time from the response's `Date` to the date it names.
    #[must_use]
    pub fn retry_after(&self) -> Option<SignedDuration> {
        let after = self.header("retry-after")?.trim();
        if let Ok(seconds) = after.parse::<f64>() {
            return SignedDuration::try_from_secs_f64(seconds)
                .ok()
                .filter(|wait| !wait.is_negative());
        }
        self.until(http_date(after)?)
    }

    /// The time from the response's `Date` to `at`, where `at` is not before
    /// it: a wait measured by the server's own clock.
    #[must_use]
    pub fn until(&self, at: Timestamp) -> Option<SignedDuration> {
        Some(at.duration_since(self.date()?)).filter(|wait| !wait.is_negative())
    }

    /// How long to wait before asking again, where its status asks for a
    /// wait: the one `named` in its body, else its `Retry-After`, else the
    /// one `waits` gives.
    #[must_use]
    pub fn wait(&self, waits: Waits, named: Option<SignedDuration>) -> Option<SignedDuration> {
        waits.after(self.status, named.or_else(|| self.retry_after()))
    }

    /// What it means where it did not succeed: a wait, as [`Self::wait`]
    /// reads one, or else `who` refusing it with what it `said`.
    #[must_use]
    pub fn failure(
        &self,
        waits: Waits,
        named: Option<SignedDuration>,
        who: &str,
        said: impl FnOnce() -> String,
    ) -> Option<Sent> {
        if let Some(wait) = self.wait(waits, named) {
            return Some(Sent::RetryAfter(wait));
        }
        (!self.succeeded()).then(|| Sent::Refused(self.refused(who, &said())))
    }

    /// Whether `who` took a request it answered with this, or else why
    /// not: what it said, and the wait it asked for, the one `named` in its
    /// body or else its `Retry-After`.
    ///
    /// # Errors
    ///
    /// Where it did not succeed.
    pub fn accepted(
        &self,
        named: Option<SignedDuration>,
        who: &str,
        said: impl FnOnce() -> String,
    ) -> Result<(), String> {
        if self.succeeded() {
            return Ok(());
        }
        let refused = self.said(who, &said());
        let waited = match named.or_else(|| self.retry_after()) {
            Some(wait) => format!("{refused}, and asked to wait {wait:#}"),
            None => refused,
        };
        Err(self.remedied(waited))
    }

    fn refused(&self, who: &str, said: &str) -> String {
        self.remedied(self.said(who, said))
    }

    fn said(&self, who: &str, said: &str) -> String {
        let status = self.status;
        match said.trim() {
            "" => format!("{who} refused it with {status}"),
            said => format!("{who} refused it with {status}: {said}"),
        }
    }

    fn remedied(&self, refused: String) -> String {
        match status::remedy(self.status) {
            Some(remedy) => format!("{refused}; {remedy}"),
            None => refused,
        }
    }
}

/// Why a header named `name` cannot carry `secret` as it is written, naming
/// the secret; none where it can.
fn uncarried(name: &str, secret: &Secret<String>) -> Option<HttpError> {
    let value = secret.expose();
    let fault = Headers::unwritable(name, value)
        .filter(|fault| matches!(fault.reason(), HeaderKind::Value))?;
    let held = match value.as_bytes().get(fault.at()) {
        Some(b' ' | b'\t') => "a space or a tab at an end",
        Some(byte) if byte.is_ascii() => "a control character",
        _ => "a character past ASCII",
    };
    Some(HttpError::Unsendable {
        reason: format!(
            "the secret {} holds {held}",
            secret.name().unwrap_or_default()
        ),
    })
}

/// The time an HTTP date names.
fn http_date(text: &str) -> Option<Timestamp> {
    jiff::fmt::rfc2822::parse(text)
        .ok()
        .map(|zoned| zoned.timestamp())
}

/// Why a request got no response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    /// The request named a host or scheme the destination may not reach.
    Refused {
        /// The URL refused, with its secrets redacted.
        url: String,
    },
    /// The host could not be reached.
    Unreachable {
        /// What the transport said.
        reason: String,
    },
    /// No connection to the host was made, so nothing of the request
    /// left.
    Unconnected {
        /// What the transport said.
        reason: String,
    },
    /// The host did not answer in time.
    TimedOut,
    /// The request was not sent, because no client sends it as it is
    /// written: a secret a header cannot carry, or a header that cannot be
    /// written as one header.
    Unsendable {
        /// Why, naming no value: the secret at fault by its name, or neither
        /// the header nor its value.
        reason: String,
    },
    /// The response's body is larger than the request reads, so none of it
    /// is held.
    Larger {
        /// The most bytes the request reads.
        most: usize,
        /// The response's status code.
        status: u16,
    },
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused { url } => write!(f, "{url} is not a host this destination may reach"),
            Self::Unreachable { reason } | Self::Unconnected { reason } => {
                write!(f, "the host could not be reached: {reason}")
            }
            Self::TimedOut => f.write_str("the host did not answer in time"),
            Self::Unsendable { reason } => {
                write!(f, "the request cannot be sent as it is written: {reason}")
            }
            Self::Larger { most, .. } => write!(f, "the response is larger than {most} bytes"),
        }
    }
}

impl HttpError {
    /// The host could not be reached, for `reason`.
    #[must_use]
    pub fn unreachable(reason: impl fmt::Display) -> Self {
        Self::Unreachable {
            reason: reason.to_string(),
        }
    }

    /// Whether the request provably never left: refused before it was
    /// sent, unsendable as it is written, or no connection was made for it.
    #[must_use]
    pub const fn unsent(&self) -> bool {
        matches!(
            self,
            Self::Refused { .. } | Self::Unsendable { .. } | Self::Unconnected { .. }
        )
    }
}

/// One request, one response.
pub trait Http: Sync {
    /// The response to `request`.
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send;
}

impl<H: Http> Http for &H {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        (**self).send(request)
    }
}

#[cfg(test)]
mod tests;
