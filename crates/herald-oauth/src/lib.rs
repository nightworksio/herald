//! What every herald crate signing in through OAuth 2.0 shares (ADR-0093,
//! ADR-0094): Microsoft's clouds and its client credentials grant, Google's
//! refresh token and service account grants, and the token a sign-in gives,
//! held in memory alone until shortly before it ends.

pub mod google;
pub mod microsoft;

use std::future::Future;

use herald_core::itself::USER_AGENT;
use herald_core::{Sent, Waits, media, unreserved};
use herald_ports::{Answered as _, Unread, signed};
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_oauth::{Client, Encoding, Error, Grant, Preview, Token};
use lunarlight_secret::{Secret, SecretText};

/// What a token answer may hold, in bytes.
pub const TOKEN_ANSWER: usize = 16_384;

/// How long before its end a held token is no longer sent.
pub const MARGIN: SignedDuration = SignedDuration::from_secs(300);

/// The token the last sign-in gave, and when it stops being sent, held by
/// Lunarlight's held token.
#[derive(Debug, Default)]
pub struct Held(lunarlight_oauth::Held);

impl Held {
    /// The token it holds at `now`, where it holds one still sent.
    #[must_use]
    pub fn current(&self, now: Timestamp) -> Option<Secret<String>> {
        self.0.current_at(now)
    }

    /// It, holding `token` until `until`.
    pub fn keep(&self, token: &Secret<String>, until: Timestamp) {
        self.0.keep_until(token.clone(), until);
    }
}

/// A sign-in service: its name, as a refusal names it, the name its token
/// goes by wherever a request shows it, and the longest it holds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Service {
    /// The service, as a refusal names it.
    pub name: &'static str,
    /// The name the token goes by wherever a request shows it, as
    /// `[REDACTED:NAME]`: a name the scrubber leaves where it stands alone,
    /// as `lunarlight_redact::reference::is_reference` says.
    pub token: &'static str,
    /// The longest a token it gives is held.
    pub longest: SignedDuration,
}

impl Service {
    /// Why a sign-in that succeeded gave no token.
    #[must_use]
    pub fn tokenless(self) -> String {
        format!("{} answered with no token herald can send", self.name)
    }

    /// Why a sign-in that gave no token, as `sent` says, leaves a request
    /// unsent.
    #[must_use]
    pub fn unsigned(self, sent: Sent) -> String {
        match sent {
            Sent::RetryAfter(wait) => {
                format!("{} asked herald to wait {wait:#} to sign in", self.name)
            }
            Sent::Refused(why) => why,
            Sent::Landed(_) => self.tokenless(),
        }
    }

    /// `answer` without its body, and what Lunarlight reads of it, its body
    /// wiped: the token it holds and how long it lasts, at most
    /// [`Self::longest`], where it holds one herald can send.
    fn minted(
        self,
        mut answer: Response,
    ) -> (Response, Result<(Secret<String>, SignedDuration), Error>) {
        let body = answer.body.take();
        let bare = answer.clone();
        answer.body = body;
        let minted = Token::read(answer).map(|token| {
            let lasts = token.expires_in().map_or(SignedDuration::ZERO, |lasts| {
                signed(lasts).unwrap_or(self.longest).min(self.longest)
            });
            let secret = Secret::named(self.token, token.access_token().expose().clone());
            (secret, lasts)
        });
        (bare, minted)
    }

    /// What a sign-in's `answer` gives: a token and how long it lasts, a
    /// wait, or why not; its body wiped either way.
    ///
    /// # Errors
    ///
    /// The wait it asks for, or why it gave no token.
    pub fn signed(
        self,
        answer: Response,
        waits: Waits,
    ) -> Result<(Secret<String>, SignedDuration), Sent> {
        let (answer, minted) = self.minted(answer);
        if let Some(failed) =
            answer.failure(waits, None, self.name, || refused(minted.as_ref().err()))
        {
            return Err(failed);
        }
        minted.map_err(|_| Sent::Refused(self.tokenless()))
    }

    /// Whether a sign-in's `answer` gave a token; its body wiped either
    /// way.
    ///
    /// # Errors
    ///
    /// Why it gave none.
    pub fn probed(self, answer: Response) -> Result<(), String> {
        let (answer, minted) = self.minted(answer);
        answer.accepted(None, self.name, || refused(minted.as_ref().err()))?;
        minted.map(|_| ()).map_err(|_| self.tokenless())
    }

    /// The token to send at `now`: the one `held` holds, or a new one from
    /// the sign-in `asking` gives, held until [`MARGIN`] before it ends;
    /// why there is none otherwise.
    ///
    /// # Errors
    ///
    /// When the sign-in got no response at all.
    pub async fn token<F>(
        self,
        held: &Held,
        (http, now, waits): (&dyn DynHttp, Timestamp, Waits),
        asking: impl FnOnce() -> F,
    ) -> Result<Result<Secret<String>, Sent>, Unread>
    where
        F: Future<Output = Result<Request, String>>,
    {
        if let Some(token) = held.current(now) {
            return Ok(Ok(token));
        }
        let request = match asking().await {
            Ok(request) => request,
            Err(why) => return Ok(Err(Sent::Refused(why))),
        };
        let (token, lasts) = match self.signed(http.send_boxed(request).await?, waits) {
            Ok(signed) => signed,
            Err(sent) => return Ok(Err(sent)),
        };
        if let Ok(until) = now.checked_add(lasts - MARGIN) {
            held.keep(&token, until);
        }
        Ok(Ok(token))
    }
}

/// `fields` as an `application/x-www-form-urlencoded` body.
#[must_use]
pub fn form(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(name, value)| format!("{name}={}", unreserved(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// The sign-in posting `body`, a form, to `url`: it accepts JSON alone,
/// reads at most [`TOKEN_ANSWER`] bytes of the answer, and shows its body
/// nowhere.
#[must_use]
pub fn asking(url: String, body: String) -> Request {
    Request::new(Method::Post, SecretText::plain(url))
        .identified(USER_AGENT)
        .header(
            "Content-Type",
            SecretText::plain("application/x-www-form-urlencoded"),
        )
        .accepting(media::JSON)
        .at_most(TOKEN_ANSWER)
        .sealed_body(body)
}

/// The sign-in presenting `grant` at `endpoint` as `client`, written by
/// Lunarlight with its fields in `order` and encoded as herald encodes a
/// form: herald's agent, JSON accepted, at most [`TOKEN_ANSWER`] bytes of
/// the answer read, and its body shown nowhere. Where a credential it
/// carries is empty, as each is in a preview, it is the request
/// Lunarlight's preview of it writes.
///
/// # Errors
///
/// Why Lunarlight writes no such request.
pub(crate) fn presenting(
    grant: Grant,
    order: &[&str],
    endpoint: &str,
    client: &Client,
) -> Result<Request, String> {
    let grant = grant
        .order(order)
        .encoding(Encoding::Unreserved)
        .within(TOKEN_ANSWER)
        .identified(USER_AGENT);
    match grant.request(endpoint, client) {
        Ok(request) => Ok(request),
        Err(refused) => grant
            .preview(endpoint, client)
            .map(|preview| previewed(&preview))
            .map_err(|_| refused.to_string()),
    }
}

/// The request `preview` shows, its body sealed.
fn previewed(preview: &Preview) -> Request {
    preview
        .headers()
        .iter()
        .fold(
            Request::new(Method::Post, SecretText::plain(preview.url())),
            |request, (name, value)| {
                request.header(name.clone(), SecretText::plain(value.as_str()))
            },
        )
        .at_most(TOKEN_ANSWER)
        .sealed_body(preview.body().to_owned())
}

/// What a sign-in that gave no token said, as Lunarlight read it in
/// `error`: its error and Microsoft Entra's first code, never its
/// description.
fn refused(error: Option<&Error>) -> String {
    let number = error
        .and_then(Error::number)
        .map(|number| format!("AADSTS{number}"));
    match (error.and_then(Error::code), number) {
        (Some(code), Some(number)) => format!("{code} ({number})"),
        (Some(code), None) => code.to_owned(),
        (None, number) => number.unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests;
