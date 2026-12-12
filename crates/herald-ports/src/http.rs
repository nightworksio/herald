use std::fmt;
use std::future::Future;

use herald_core::status;
use herald_core::{Sent, Waits};
use jiff::{SignedDuration, Timestamp};
use zeroize::Zeroize as _;

use crate::outbound::Outbound;
use crate::secret::{Secret, SecretText};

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
    /// `last_modified`, each where given.
    #[must_use]
    pub fn conditional(self, etag: Option<&str>, last_modified: Option<&str>) -> Self {
        let request = match etag {
            Some(etag) => self.header("If-None-Match", SecretText::plain(etag)),
            None => self,
        };
        match last_modified {
            Some(modified) => request.header("If-Modified-Since", SecretText::plain(modified)),
            None => request,
        }
    }

    /// The request carrying `token` as its bearer token.
    #[must_use]
    pub fn bearer(self, token: Secret) -> Self {
        self.header(
            "Authorization",
            SecretText::plain("Bearer ").then_secret(token),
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
    /// written: a header that cannot be written as one header.
    Unsendable {
        /// Why, naming neither the header nor its value.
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
mod tests {
    use super::*;

    #[test]
    fn a_wiped_answer_holds_nothing_of_its_body() {
        let mut answer = Response {
            status: 200,
            headers: Vec::new(),
            body: b"held".to_vec(),
        };
        answer.wipe();
        assert_eq!(answer.body, b"");
    }

    #[test]
    fn a_request_reads_no_more_than_its_cap_its_ask_and_the_ceiling() {
        let request = || Request::new(Method::Get, SecretText::plain("https://example.org"));
        assert_eq!(request().most, Outbound::BODY_MOST);
        assert_eq!(request().at_most(usize::MAX).most, Outbound::BODY_MOST);
        assert_eq!(request().at_most(10).most, 10);
        assert_eq!(request().within(Outbound::BODY).most, Outbound::BODY);
        assert_eq!(request().at_most(10).within(20).most, 10);
        assert_eq!(request().at_most(20).within(10).most, 10);
    }

    #[test]
    fn only_a_get_or_a_request_said_repeatable_repeats() {
        let request = |method| Request::new(method, SecretText::plain("https://example.org"));
        assert!(request(Method::Get).repeats());
        for method in [Method::Post, Method::Put, Method::Patch, Method::Delete] {
            assert!(!request(method).repeats(), "{method:?}");
            assert!(request(method).repeatable().repeats(), "{method:?}");
        }
    }

    #[test]
    fn a_request_asks_for_the_type_it_accepts() {
        let request = Request::new(Method::Get, SecretText::plain("https://example.org"))
            .accepting("application/json");
        let held: Vec<(&str, String)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.redacted()))
            .collect();
        assert_eq!(held, [("Accept", "application/json".to_owned())]);
    }

    #[test]
    fn a_replaced_header_is_held_once_whatever_its_case() {
        let request = Request::new(Method::Get, SecretText::plain("https://example.org"))
            .header("accept", SecretText::plain("a"))
            .header("X-Kept", SecretText::plain("k"))
            .accepting("b")
            .replacing("Accept", SecretText::plain("c"));
        let held: Vec<(&str, String)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.redacted()))
            .collect();
        assert_eq!(
            held,
            [("X-Kept", "k".to_owned()), ("Accept", "c".to_owned())]
        );
    }

    fn answered(headers: &[(&str, &str)]) -> Response {
        Response {
            status: 429,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            body: Vec::new(),
        }
    }

    const SENT: (&str, &str) = ("Date", "Sun, 08 Nov 2026 22:00:00 GMT");

    #[test]
    fn only_401_and_403_refuse_a_credential() {
        let refuses = |status| {
            Response {
                status,
                ..answered(&[])
            }
            .refuses_credential()
        };
        assert!(refuses(401));
        assert!(refuses(403));
        assert!(!refuses(400));
        assert!(!refuses(402));
        assert!(!refuses(404));
        assert!(!refuses(429));
    }

    #[test]
    fn retry_after_names_seconds_or_a_date_measured_from_the_answer_s_own() {
        let after = |value| answered(&[SENT, ("Retry-After", value)]).retry_after();
        assert_eq!(after("120"), Some(SignedDuration::from_secs(120)));
        assert_eq!(after(" 1.5 "), Some(SignedDuration::from_millis(1_500)));
        assert_eq!(after("0"), Some(SignedDuration::ZERO));
        assert_eq!(
            after("Sun, 08 Nov 2026 22:05:00 GMT"),
            Some(SignedDuration::from_mins(5))
        );
        for unread in ["-1", "NaN", "inf", "soon", "Sun, 08 Nov 2026 21:59:59 GMT"] {
            assert_eq!(after(unread), None, "{unread}");
        }
        assert_eq!(answered(&[]).retry_after(), None);
        let undated = answered(&[("retry-after", "Sun, 08 Nov 2026 22:05:00 GMT")]);
        assert_eq!(undated.retry_after(), None);
        assert_eq!(
            answered(&[("retry-after", "7")]).retry_after(),
            Some(SignedDuration::from_secs(7))
        );
    }

    fn status(status: u16, headers: &[(&str, &str)]) -> Response {
        Response {
            status,
            ..answered(headers)
        }
    }

    const WAITS: Waits = Waits {
        outage: SignedDuration::from_secs(3),
        limited: SignedDuration::from_secs(9),
    };

    #[test]
    fn a_wait_is_the_one_the_body_names_else_retry_after_else_the_status_s_own() {
        let named = Some(SignedDuration::from_secs(1));
        let limited = status(429, &[("Retry-After", "2")]);
        assert_eq!(limited.wait(WAITS, named), named);
        assert_eq!(
            limited.wait(WAITS, None),
            Some(SignedDuration::from_secs(2))
        );
        assert_eq!(status(429, &[]).wait(WAITS, None), Some(WAITS.limited));
        assert_eq!(status(503, &[]).wait(WAITS, None), Some(WAITS.outage));
        assert_eq!(
            status(400, &[("Retry-After", "2")]).wait(WAITS, named),
            None
        );
    }

    #[test]
    fn trouble_is_a_wait_a_refusal_naming_who_and_what_was_said_or_none() {
        let said = || " Missing Access ".to_owned();
        assert_eq!(
            status(429, &[]).failure(WAITS, None, "Discord", said),
            Some(Sent::RetryAfter(WAITS.limited))
        );
        assert_eq!(
            status(403, &[]).failure(WAITS, None, "Discord", said),
            Some(Sent::Refused(
                "Discord refused it with 403: Missing Access; check what herald's credential is allowed to do there".to_owned()
            ))
        );
        assert_eq!(
            status(404, &[]).failure(WAITS, None, "the inbox", String::new),
            Some(Sent::Refused(
                "the inbox refused it with 404; check the names and ids the config gives"
                    .to_owned()
            ))
        );
        assert_eq!(status(204, &[]).failure(WAITS, None, "Discord", said), None);
    }

    #[test]
    fn took_says_what_was_refused_and_any_wait_asked_for() {
        let said = || "slow down".to_owned();
        assert_eq!(status(200, &[]).accepted(None, "Slack", said), Ok(()));
        assert_eq!(
            status(500, &[]).accepted(None, "Slack", String::new),
            Err("Slack refused it with 500".to_owned())
        );
        assert_eq!(
            status(429, &[("Retry-After", "3")]).accepted(None, "Slack", said),
            Err("Slack refused it with 429: slow down, and asked to wait 3s; herald sent more than the platform takes at once".to_owned())
        );
        assert_eq!(
            status(429, &[]).accepted(Some(SignedDuration::from_millis(1_500)), "Slack", said),
            Err("Slack refused it with 429: slow down, and asked to wait 1s 500ms; herald sent more than the platform takes at once".to_owned())
        );
    }

    #[test]
    fn a_wait_until_a_time_is_measured_from_the_answer_s_date() {
        let sent = answered(&[SENT]);
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        assert_eq!(sent.date(), Some(at("2026-11-08T22:00:00Z")));
        assert_eq!(
            sent.until(at("2026-11-08T22:00:30Z")),
            Some(SignedDuration::from_secs(30))
        );
        assert_eq!(
            sent.until(at("2026-11-08T22:00:00Z")),
            Some(SignedDuration::ZERO)
        );
        assert_eq!(sent.until(at("2026-11-08T21:00:00Z")), None);
        assert_eq!(answered(&[]).until(at("2026-11-08T22:00:30Z")), None);
        assert_eq!(answered(&[("Date", "yesterday")]).date(), None);
    }

    #[test]
    fn each_method_is_spelled_as_http_spells_it() {
        let methods = [
            Method::Get,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
        ];
        let names: Vec<&str> = methods.iter().map(|method| method.as_str()).collect();
        assert_eq!(names, ["GET", "POST", "PUT", "PATCH", "DELETE"]);
    }

    #[test]
    fn a_request_displays_with_its_secrets_redacted() {
        let request = Request::new(
            Method::Post,
            SecretText::plain("https://discord.com/api/v10/channels/1/messages"),
        )
        .header(
            "Authorization",
            SecretText::plain("Bot ").then_secret(Secret::new("TOKEN", "hunter2")),
        )
        .header("Content-Type", SecretText::plain(herald_core::media::JSON))
        .body(r#"{"content":"hi"}"#);
        assert_eq!(
            request.with_body().to_string(),
            "POST https://discord.com/api/v10/channels/1/messages\nAuthorization: Bot «secret:TOKEN»\nContent-Type: application/json\n\n{\"content\":\"hi\"}"
        );
        assert_eq!(
            request.to_string(),
            "POST https://discord.com/api/v10/channels/1/messages\nAuthorization: Bot «secret:TOKEN»\nContent-Type: application/json\n\n16 bytes"
        );
    }

    #[test]
    fn a_request_carries_a_bearer_token_and_herald_s_user_agent() {
        let request = Request::new(Method::Get, SecretText::plain("https://example.org"))
            .bearer(Secret::new("TOKEN", "hunter2"))
            .identified();
        assert_eq!(
            request.to_string(),
            format!(
                "GET https://example.org\nAuthorization: Bearer «secret:TOKEN»\nUser-Agent: {USER_AGENT}"
            )
        );
        assert_eq!(request.headers[0].1.expose(), "Bearer hunter2");
    }

    #[test]
    fn a_sealed_body_is_sent_as_it_is_and_shown_by_its_length_alone() {
        let request = Request::new(Method::Post, SecretText::plain("https://hub.example/auth"))
            .header(
                "Authorization",
                SecretText::plain("Bearer ").then_secret(Secret::new("HUB", "pat-1")),
            )
            .sealed_body(r#"{"secret":"pat-1"}"#);
        assert_eq!(request.body, br#"{"secret":"pat-1"}"#);
        assert!(request.sealed);
        let shown = [
            request.to_string(),
            request.with_body().to_string(),
            format!("{request:?}"),
        ];
        for shown in &shown {
            assert!(!shown.contains("pat-1"), "{shown}");
        }
        assert!(shown[1].ends_with("«sealed: 18 bytes»"), "{}", shown[1]);
        assert!(shown[2].contains("18 bytes"), "{}", shown[2]);
        assert!(!Request::new(Method::Get, SecretText::plain("https://example.org")).sealed);
    }

    #[test]
    fn a_request_without_a_body_displays_no_blank_line() {
        let request = Request::new(Method::Get, SecretText::plain("https://example.org"));
        assert_eq!(request.to_string(), "GET https://example.org");
        assert_eq!(request.with_body().to_string(), "GET https://example.org");
    }

    #[test]
    fn a_base_reads_as_its_url_or_as_every_public_address() {
        assert_eq!(
            Base::At("https://discord.com/api").to_string(),
            "https://discord.com/api"
        );
        assert_eq!(Base::Public.to_string(), "every public address");
        let bases = [
            "https://a.example".to_owned(),
            "https://b.example".to_owned(),
        ];
        assert_eq!(
            Base::Among(&bases).to_string(),
            "https://a.example, https://b.example"
        );
        assert_eq!(Base::Among(&bases).bases(), Some(bases.to_vec()));
        assert_eq!(
            Base::At("https://a.example").bases(),
            Some(vec!["https://a.example".to_owned()])
        );
        assert_eq!(Base::Public.bases(), None);
    }

    #[test]
    fn a_response_finds_its_headers_without_regard_to_case() {
        let response = Response {
            status: 200,
            headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
            body: Vec::new(),
        };
        assert_eq!(response.header("content-type"), Some("application/json"));
        assert_eq!(response.header("etag"), None);
    }

    #[test]
    fn only_a_json_content_type_is_json_whatever_its_parameters() {
        let typed = |value: Option<&str>| Response {
            status: 403,
            headers: value
                .map(|value| vec![("content-type".to_owned(), value.to_owned())])
                .unwrap_or_default(),
            body: b"{}".to_vec(),
        };
        assert!(typed(Some("application/json")).is_json());
        assert!(typed(Some(" Application/JSON ; charset=utf-8")).is_json());
        assert!(!typed(Some("text/html; charset=utf-8")).is_json());
        assert!(!typed(Some("application/jsonp")).is_json());
        assert!(!typed(None).is_json());
    }

    #[test]
    fn only_a_2xx_status_succeeded() {
        let response = |status| Response {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        };
        assert!(!response(199).succeeded());
        assert!(response(200).succeeded());
        assert!(response(299).succeeded());
        assert!(!response(300).succeeded());
    }

    #[test]
    fn an_unsendable_request_reads_as_its_cause_and_never_left() {
        let unsendable = HttpError::Unsendable {
            reason: "a header value ends in a space".to_owned(),
        };
        assert_eq!(
            unsendable.to_string(),
            "the request cannot be sent as it is written: a header value ends in a space"
        );
        assert!(unsendable.unsent());
    }

    #[test]
    fn every_http_error_reads_as_a_sentence() {
        assert_eq!(
            HttpError::Refused {
                url: "http://10.0.0.1".to_owned()
            }
            .to_string(),
            "http://10.0.0.1 is not a host this destination may reach"
        );
        assert_eq!(
            HttpError::unreachable("dns").to_string(),
            "the host could not be reached: dns"
        );
        assert_eq!(
            HttpError::TimedOut.to_string(),
            "the host did not answer in time"
        );
        let unconnected = HttpError::Unconnected {
            reason: "connection refused".to_owned(),
        };
        assert_eq!(
            unconnected.to_string(),
            "the host could not be reached: connection refused"
        );
        assert!(unconnected.unsent());
        assert!(HttpError::Refused { url: String::new() }.unsent());
        assert!(!HttpError::unreachable("reset").unsent());
        assert!(!HttpError::TimedOut.unsent());
        let larger = HttpError::Larger {
            most: 4,
            status: 200,
        };
        assert_eq!(larger.to_string(), "the response is larger than 4 bytes");
        assert!(!larger.unsent());
    }
}
