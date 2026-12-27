//! A forge's answer that the rate limit on its token or address was
//! reached, told apart from a refusal: GitHub sends some as 403, which
//! would otherwise read as a token without the permission.

use herald_core::status::{FORBIDDEN, OK};
use herald_kinds::Unpolled;
use herald_ports::{Answered as _, signed};
use herald_wire::SourceError;
use jiff::SignedDuration;
use lunarlight_http::Response;
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::Forge;

/// What GitHub's error body says, by its documented shape.
#[derive(Deserialize)]
struct Said {
    message: String,
}

/// The errors a GraphQL answer carries.
#[derive(Deserialize)]
struct Erred {
    #[serde(default)]
    errors: Vec<IgnoredAny>,
}

/// Whether `answer` says `forge`'s rate limit was reached: by its status and
/// headers, as every forge says one; or on GitHub in the message of a 403,
/// as GitHub, GitHub Enterprise Server and GHE.com send their secondary
/// limits, or as a GraphQL answer of 200 that carries errors and asks to
/// retry after a while or says no request is left.
fn reached(forge: Forge, answer: &Response) -> bool {
    if answer.rate_limited() {
        return true;
    }
    if forge != Forge::GitHub {
        return false;
    }
    match answer.status {
        FORBIDDEN => serde_json::from_slice::<Said>(answer.whole())
            .is_ok_and(|said| said.message.to_ascii_lowercase().contains("rate limit")),
        OK => {
            serde_json::from_slice::<Erred>(answer.whole())
                .is_ok_and(|erred| !erred.errors.is_empty())
                && (answer.retry_after().is_some() || answer.rate_limit_remaining() == Some(0))
        }
        _ => false,
    }
}

/// What `forge` said in `answer` to a read of `what`, where it says the
/// forge's rate limit was reached: with when it resets, where the forge
/// said.
fn said(forge: Forge, what: &str, answer: &Response) -> Option<String> {
    reached(forge, answer).then(|| limit_reached(what, answer.rate_limit_wait().and_then(signed)))
}

/// The sentence of a read of `what` that a forge's rate limit stopped, which
/// resets in `resets` where the forge said.
pub(crate) fn limit_reached(what: &str, resets: Option<SignedDuration>) -> String {
    let when = resets.map_or_else(
        || "it did not say when the limit resets".to_owned(),
        |wait| format!("the limit resets in {wait:#}"),
    );
    format!("{what} could not be read: the forge's rate limit was reached; {when}")
}

/// The stop of a read of `what` that `forge` answered with `answer`, where
/// it says the forge's rate limit was reached: with when it resets, where
/// the forge said.
pub(crate) fn limited(forge: Forge, what: &str, answer: &Response) -> Option<Unpolled> {
    said(forge, what, answer).map(Unpolled::RateLimited)
}

/// Whether `answer` to a read of `what` on `forge` is an answer, as a
/// source's error: a rate limit reached is said as one, and any other
/// failure by its status.
///
/// # Errors
///
/// Where it did not succeed.
pub(crate) fn answered(
    forge: Forge,
    what: &'static str,
    answer: &Response,
) -> Result<(), SourceError> {
    if let Some(reason) = said(forge, what, answer) {
        return Err(SourceError::RateLimited { reason });
    }
    herald_wire::answered(what, answer)
}

/// Whether `answer` to a read of `what` on `forge` is an answer: a rate
/// limit reached stops the read as one, and any other failure by its
/// status (ADR-0125).
///
/// # Errors
///
/// Where it did not succeed.
pub(crate) fn checked(forge: Forge, what: &'static str, answer: &Response) -> Result<(), Unpolled> {
    answered(forge, what, answer).map_err(Unpolled::unread)
}

#[cfg(test)]
mod tests;
