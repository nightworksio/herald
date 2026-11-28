//! What every herald crate signing in through OAuth 2.0 shares (ADR-0093,
//! ADR-0094): Microsoft's clouds and its client credentials grant, Google's
//! refresh token and service account grants, and the token a sign-in gives,
//! held in memory alone until shortly before it ends.

pub mod google;
pub mod microsoft;

use std::future::Future;
use std::sync::{PoisonError, RwLock};

use herald_core::{Sent, Waits, media, unreserved};
use herald_ports::{DynHttp, HttpError, Method, Request, Response, Secret, SecretText};
use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;

/// What a token answer may hold, in bytes.
pub const TOKEN_ANSWER: usize = 16_384;

/// How long before its end a held token is no longer sent.
pub const MARGIN: SignedDuration = SignedDuration::from_secs(300);

/// The longest error code a refusal is named by.
const ERROR_MOST: usize = 64;

/// The token a sign-in answers, as much of it as herald reads.
#[derive(Deserialize)]
struct Answered {
    access_token: Option<String>,
    expires_in: Option<i64>,
}

/// What a refused sign-in names: its error, and Microsoft Entra's codes.
#[derive(Deserialize)]
struct Refusal {
    error: Option<String>,
    #[serde(default)]
    error_codes: Vec<u64>,
}

/// The token the last sign-in gave, and when it stops being sent.
#[derive(Debug, Default)]
pub struct Held(RwLock<Option<(Secret, Timestamp)>>);

impl Held {
    /// The token it holds at `now`, where it holds one still sent.
    #[must_use]
    pub fn current(&self, now: Timestamp) -> Option<Secret> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .filter(|(_, until)| now < *until)
            .map(|(token, _)| token.clone())
    }

    /// It, holding `token` until `until`.
    pub fn keep(&self, token: Secret, until: Timestamp) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Some((token, until));
    }
}

/// A sign-in service: its name, as a refusal names it, the name its token
/// goes by wherever a request shows it, and the longest it holds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Service {
    /// The service, as a refusal names it.
    pub name: &'static str,
    /// The name the token goes by wherever a request shows it.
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

    /// The token `answer` holds and how long it lasts, at most
    /// [`Self::longest`], where it holds one herald can send; its body
    /// wiped either way.
    fn minted(self, answer: &mut Response) -> Option<(Secret, SignedDuration)> {
        let read = serde_json::from_slice::<Answered>(&answer.body).ok();
        answer.wipe();
        let Answered {
            access_token,
            expires_in,
        } = read?;
        let token = access_token.filter(|token| sendable(token))?;
        let lasts = expires_in
            .map_or(SignedDuration::ZERO, SignedDuration::from_secs)
            .clamp(SignedDuration::ZERO, self.longest);
        Some((Secret::new(self.token, token), lasts))
    }

    /// What a sign-in's `answer` gives: a token and how long it lasts, a
    /// wait, or why not; its body wiped either way.
    ///
    /// # Errors
    ///
    /// The wait it asks for, or why it gave no token.
    pub fn signed(
        self,
        mut answer: Response,
        waits: Waits,
    ) -> Result<(Secret, SignedDuration), Sent> {
        if let Some(failed) = answer.failure(waits, None, self.name, || refused(&answer)) {
            answer.wipe();
            return Err(failed);
        }
        self.minted(&mut answer)
            .ok_or_else(|| Sent::Refused(self.tokenless()))
    }

    /// Whether a sign-in's `answer` gave a token; its body wiped either
    /// way.
    ///
    /// # Errors
    ///
    /// Why it gave none.
    pub fn probed(self, mut answer: Response) -> Result<(), String> {
        let taken = match answer.accepted(None, self.name, || refused(&answer)) {
            Ok(()) if self.minted(&mut answer).is_some() => Ok(()),
            Ok(()) => Err(self.tokenless()),
            Err(why) => Err(why),
        };
        answer.wipe();
        taken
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
    ) -> Result<Result<Secret, Sent>, HttpError>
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
            held.keep(token.clone(), until);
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
        .identified()
        .header(
            "Content-Type",
            SecretText::plain("application/x-www-form-urlencoded"),
        )
        .accepting(media::JSON)
        .at_most(TOKEN_ANSWER)
        .sealed_body(body)
}

/// What a refused sign-in said: its error and Microsoft Entra's first
/// code, never its description.
fn refused(response: &Response) -> String {
    let refusal = serde_json::from_slice::<Refusal>(&response.body).ok();
    let error = refusal
        .as_ref()
        .and_then(|refusal| refusal.error.as_deref())
        .filter(|error| {
            error.len() <= ERROR_MOST
                && error
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
        });
    let code = refusal
        .as_ref()
        .and_then(|refusal| refusal.error_codes.first())
        .map(|code| format!("AADSTS{code}"));
    match (error, code) {
        (Some(error), Some(code)) => format!("{error} ({code})"),
        (Some(said), None) => said.to_owned(),
        (None, Some(said)) => said,
        (None, None) => String::new(),
    }
}

/// Whether `token` may go in a header as it is: printable ASCII, no space.
fn sendable(token: &str) -> bool {
    !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_graphic())
}

#[cfg(test)]
mod tests;
