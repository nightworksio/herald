//! A peer's answer checked before its body is read: signed by a key the
//! reader trusts, over its status, type, body's digest and the URL it
//! answers, live now, and carrying the digest of the body it came with
//! (ADR-0046); an answer saying nothing changed signed over its status,
//! the entity tag asked for and the URL it answers (ADR-0049).

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use lunarlight_signature::digest::{CONTENT_DIGEST, check};
use lunarlight_signature::message::Component;

use crate::keys::{Key, method};
use crate::message::{Message, Presented, Refusal, demands, joined, presented};

/// The header naming what a body is.
pub const CONTENT_TYPE: &str = "content-type";

/// The header naming an answer's entity tag.
pub const ETAG: &str = "etag";

/// A peer's answer to a request.
#[derive(Debug, Clone, Copy)]
pub struct Answer<'a> {
    /// The request's method.
    pub method: &'a str,
    /// The request's full URL.
    pub url: &'a str,
    /// The answer's status code.
    pub status: u16,
    /// The answer's fields, in order.
    pub fields: &'a [(String, String)],
    /// The answer's body.
    pub body: &'a [u8],
}

/// What the reader holds an answer's signature to.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    /// The most bytes a signature field or a digest may hold.
    pub fields: usize,
    /// Now.
    pub now: Timestamp,
    /// How many seconds its creation may lie ahead of now, or its expiry
    /// behind.
    pub skew: i64,
    /// The most seconds it may live.
    pub longest: i64,
}

/// Why an answer is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unanswered {
    /// Its signature is missing, unreadable or does not meet the demands.
    Refused(Refusal),
    /// It carries no digest, or one of another body.
    Undigested,
    /// It is signed by a key the reader does not trust: its id.
    Stranger(String),
    /// It says nothing changed, its signature covering another entity tag
    /// than the one asked for.
    Retagged,
}

impl fmt::Display for Unanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Undigested => write!(f, "the answer carries no digest of its body"),
            Self::Stranger(keyid) => {
                write!(f, "the answer is signed by {keyid}, a key not trusted")
            }
            Self::Retagged => write!(
                f,
                "the answer says nothing changed of another entity tag than the one asked for"
            ),
        }
    }
}

/// What every answer's signature must cover: its status, type and body's
/// digest, and the URL of the request it answers.
#[must_use]
pub fn demanded() -> [Component; 4] {
    [
        Component::Status,
        Component::field(CONTENT_TYPE),
        Component::field(CONTENT_DIGEST),
        Component::TargetUri.of_request(),
    ]
}

/// What every answer saying nothing changed must cover: its status, its
/// entity tag, and the URL of the request it answers.
#[must_use]
pub fn demanded_unchanged() -> [Component; 3] {
    [
        Component::Status,
        Component::field(ETAG),
        Component::TargetUri.of_request(),
    ]
}

/// The key among `keys`, each of the instance on `domain`, that signed
/// `answer`, and its signature, whose bytes are still to be checked against
/// that key; checked against `bounds`, and against the digest of its body.
///
/// # Errors
///
/// Its signature is missing, unreadable, covers too little or is not live;
/// its digest is missing or of another body; or a key not among `keys`
/// signed it.
pub fn checked<'k>(
    answer: &Answer<'_>,
    domain: &str,
    keys: &'k [Key],
    bounds: Bounds,
) -> Result<(&'k Key, Presented), Unanswered> {
    let shown = met(answer, &demanded(), bounds)?;
    let digests = joined(answer.fields, CONTENT_DIGEST).unwrap_or_default();
    if check(&digests, answer.body, bounds.fields).is_err() {
        return Err(Unanswered::Undigested);
    }
    Ok((trusted(keys, domain, &shown)?, shown))
}

/// The key among `keys`, each of the instance on `domain`, that signed
/// `answer`, saying nothing changed of the entity tag `etag`, and its
/// signature, whose bytes are still to be checked against that key;
/// checked against `bounds`. Its body is not read.
///
/// # Errors
///
/// Its signature is missing, unreadable, covers too little or is not live;
/// it covers another entity tag than `etag`; or a key not among `keys`
/// signed it.
pub fn unchanged<'k>(
    answer: &Answer<'_>,
    domain: &str,
    keys: &'k [Key],
    bounds: Bounds,
    etag: &str,
) -> Result<(&'k Key, Presented), Unanswered> {
    let shown = met(answer, &demanded_unchanged(), bounds)?;
    if entity_tag(answer, &shown).as_deref() != Some(etag) {
        return Err(Unanswered::Retagged);
    }
    Ok((trusted(keys, domain, &shown)?, shown))
}

/// The entity tag `answer` carries, where its signature `shown` covers it.
#[must_use]
pub fn entity_tag(answer: &Answer<'_>, shown: &Presented) -> Option<String> {
    if !shown.input().components().contains(&Component::field(ETAG)) {
        return None;
    }
    message(answer).field(ETAG)
}

/// `answer` as a message whose signature is read.
fn message<'a>(answer: &Answer<'a>) -> Message<'a> {
    Message {
        method: answer.method,
        url: answer.url,
        status: Some(answer.status),
        fields: answer.fields,
    }
}

/// The signature `answer` carries, meeting `components` within `bounds`.
fn met(
    answer: &Answer<'_>,
    components: &[Component],
    bounds: Bounds,
) -> Result<Presented, Unanswered> {
    let shown = presented(&message(answer), bounds.fields).map_err(Unanswered::Refused)?;
    let demands = demands(
        components,
        false,
        SignedDuration::from_secs(bounds.skew),
        SignedDuration::from_secs(bounds.longest),
    );
    shown
        .meets(&demands, bounds.now)
        .map_err(Unanswered::Refused)?;
    Ok(shown)
}

/// The key among `keys`, each of the instance on `domain`, that `shown`
/// names.
fn trusted<'k>(keys: &'k [Key], domain: &str, shown: &Presented) -> Result<&'k Key, Unanswered> {
    keys.iter()
        .find(|key| method(domain, key) == shown.keyid())
        .ok_or_else(|| Unanswered::Stranger(shown.keyid().to_owned()))
}

#[cfg(test)]
mod tests;
