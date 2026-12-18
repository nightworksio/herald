//! A peer's request checked before its body is read (ADR-0054): signed
//! once, by a nonce, over its method, URL, type and body's digest, and
//! live now; then, once its key's peer allows its size, carrying the
//! digest of the body it came with. Which peer's key signed it, and
//! whether the signature holds, the receiver decides.

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use lunarlight_signature::digest::{CONTENT_DIGEST, check};
use lunarlight_signature::message::Component;

use crate::answer::{Bounds, CONTENT_TYPE};
use crate::message::{Message, Presented, Refusal, demands, presented};

/// A peer's request.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// Its method.
    pub method: &'a str,
    /// Its full URL.
    pub url: &'a str,
    /// Its fields, in order.
    pub fields: &'a [(String, String)],
    /// Its body.
    pub body: &'a [u8],
}

/// Why a request is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unrequested {
    /// Its signature is missing, unreadable or does not meet the demands.
    Refused(Refusal),
    /// It carries no digest, or one of another body.
    Undigested,
}

impl fmt::Display for Unrequested {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Undigested => write!(f, "the request carries no digest of its body"),
        }
    }
}

/// What every request's signature must cover: its method, URL, type and
/// body's digest.
#[must_use]
pub fn demanded() -> [Component; 4] {
    [
        Component::Method,
        Component::TargetUri,
        Component::field(CONTENT_TYPE),
        Component::field(CONTENT_DIGEST),
    ]
}

/// A request whose signature meets the demands, its body not yet read.
#[derive(Debug, Clone)]
pub struct Signed<'a> {
    request: Request<'a>,
    fields: usize,
    shown: Presented,
}

impl Signed<'_> {
    /// The id of the key its signature names.
    #[must_use]
    pub fn keyid(&self) -> &str {
        self.shown.keyid()
    }

    /// When its signature expires.
    #[must_use]
    pub fn expires(&self) -> Timestamp {
        self.shown.input().expires().unwrap_or_default()
    }

    /// The nonce its signature carries.
    #[must_use]
    pub fn nonce(&self) -> &str {
        self.shown.input().nonce().unwrap_or_default()
    }

    /// Its signature, whose key and bytes are still to be checked, once
    /// the request carries the digest of its body.
    ///
    /// # Errors
    ///
    /// Its digest is missing or of another body.
    pub fn digested(self) -> Result<Presented, Unrequested> {
        let digests = message(&self.request)
            .field(CONTENT_DIGEST)
            .unwrap_or_default();
        if check(&digests, self.request.body, self.fields).is_err() {
            return Err(Unrequested::Undigested);
        }
        Ok(self.shown)
    }
}

/// The signature `request` carries, its body not yet read, once it meets
/// the demands within `bounds` and is single-use.
///
/// # Errors
///
/// Its signature is missing, unreadable, covers too little, carries no
/// nonce or is not live.
pub fn checked<'a>(request: &Request<'a>, bounds: Bounds) -> Result<Signed<'a>, Unrequested> {
    let shown = presented(&message(request), bounds.fields).map_err(Unrequested::Refused)?;
    let demanded = demanded();
    let demands = demands(
        &demanded,
        true,
        SignedDuration::from_secs(bounds.skew),
        SignedDuration::from_secs(bounds.longest),
    );
    shown
        .meets(&demands, bounds.now)
        .map_err(Unrequested::Refused)?;
    Ok(Signed {
        request: *request,
        fields: bounds.fields,
        shown,
    })
}

/// `request` as a message whose signature is read.
const fn message<'a>(request: &Request<'a>) -> Message<'a> {
    Message {
        method: request.method,
        url: request.url,
        status: None,
        fields: request.fields,
    }
}

#[cfg(test)]
mod tests;
