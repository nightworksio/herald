//! What an inbound ActivityPub activity claims about who signed it, read
//! from its raw headers and body before anything parses the body
//! (ADR-0007).
//!
//! The claim names the bytes that were signed and the signature over them.
//! Checking it is left to a `Verifier`, so this step holds no key.

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use lunarlight_crypto::{PublicKey, decode_base64, encode_hex, pem};

use crate::activity::RSA_SHA256;
use crate::bounds::Inbound;
use crate::der::PUBLIC_KEY;

/// What an ActivityPub activity claims: that `signature` signs `message`
/// under RSA with SHA-256, by the key `signer` names.
#[derive(Clone, PartialEq, Eq)]
pub struct Claim {
    /// The bytes that were signed.
    pub message: Vec<u8>,
    /// The signature over them.
    pub signature: Vec<u8>,
    /// What makes this delivery that delivery, as its signature covers it,
    /// which the store admits once (ADR-0013): the signature, in hex.
    pub delivery: String,
    /// The key it names its signer by: an actor's `keyId`.
    pub signer: String,
}

impl fmt::Debug for Claim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Claim")
            .field("message", &format_args!("{} bytes", self.message.len()))
            .field("signature", &format_args!("held back"))
            .field("delivery", &self.delivery)
            .field("signer", &self.signer)
            .finish()
    }
}

/// Why a request is refused before its signature is checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// A header an activity is signed with is missing.
    Unsigned {
        /// The header.
        header: &'static str,
    },
    /// A header an activity is signed with is not in its form.
    Malformed {
        /// The header.
        header: &'static str,
    },
    /// The signed timestamp lies outside the replay window, this wide
    /// either way.
    Stale {
        /// The replay window.
        window: SignedDuration,
    },
    /// A header an activity must sign is not among those signed.
    Uncovered {
        /// The header.
        header: &'static str,
    },
    /// A header does not match the body it was sent with.
    Unmatched {
        /// The header.
        header: &'static str,
    },
    /// It was signed for another host than this herald.
    Misdirected,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsigned { header } => write!(f, "the request carries no {header}"),
            Self::Malformed { header } => write!(f, "the request's {header} is not in its form"),
            Self::Stale { window } => write!(
                f,
                "the request was signed more than {} minutes from now, so it is taken for a replay; check that the sender's clock and herald's are set right",
                window.as_mins()
            ),
            Self::Uncovered { header } => {
                write!(f, "the request's signature does not cover its {header}")
            }
            Self::Unmatched { header } => {
                write!(f, "the request's {header} does not match its body")
            }
            Self::Misdirected => f.write_str("the request was signed for another host"),
        }
    }
}

/// The token an `Authorization` header's value carries under the bearer
/// scheme, its scheme named in any case, where it carries one that is not
/// empty.
#[must_use]
pub fn bearer(authorization: &str) -> Option<&str> {
    let (scheme, token) = authorization.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

fn header_of<'a>(headers: &[(&str, &'a str)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, value)| *value)
}

fn required<'a>(headers: &[(&str, &'a str)], header: &'static str) -> Result<&'a str, Refusal> {
    header_of(headers, header).ok_or(Refusal::Unsigned { header })
}

/// The pseudo-header a signature names its request's method and path by.
const TARGET: &str = "(request-target)";
/// The headers an ActivityPub signature must cover, and `digest` beside
/// them where a body is sent.
const COVERED: [&str; 3] = [TARGET, "host", "date"];

/// Where an ActivityPub request was sent, as the driver read it from the
/// request itself and from its config, never from the sender's headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Addressed<'a> {
    /// `<method> <path>`, the method in lowercase and the path with its
    /// query, as `(request-target)` signs it.
    pub target: &'a str,
    /// The host herald serves, from its config, which the signed `host`
    /// must be.
    pub audience: &'a str,
}

/// The claim of an ActivityPub activity sent to `addressed`, with its
/// `headers` and raw `body`, at `now`, within `bounds` (ADR-0007): the
/// signing string of the headers its `Signature` names, with its `Date`
/// inside the replay window and its `Digest` the body's.
///
/// # Errors
///
/// Why it is refused before any signature is checked.
pub fn activity_claim(
    addressed: Addressed<'_>,
    headers: &[(&str, &str)],
    body: &[u8],
    now: Timestamp,
    bounds: &Inbound,
) -> Result<Claim, Refusal> {
    const SIGNATURE: &str = "Signature";
    const DATE: &str = "Date";
    const DIGEST: &str = "Digest";
    let malformed = Refusal::Malformed { header: SIGNATURE };
    let params = parameters(required(headers, SIGNATURE)?).ok_or(malformed.clone())?;
    let param = |name: &str| {
        params
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    if !matches!(param("algorithm"), None | Some(RSA_SHA256 | "hs2019")) {
        return Err(malformed);
    }
    let signer = param("keyId")
        .filter(|signer| !signer.is_empty())
        .ok_or(malformed.clone())?;
    let signature = param("signature")
        .and_then(decode_base64)
        .filter(|signature| !signature.is_empty())
        .ok_or(malformed.clone())?;
    let named = param("headers").unwrap_or("date");
    if named.split(' ').filter(|name| !name.is_empty()).count() > bounds.covered {
        return Err(malformed);
    }
    let covered: Vec<String> = named
        .split(' ')
        .filter(|name| !name.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let digested = (!body.is_empty()).then_some("digest");
    for header in COVERED.into_iter().chain(digested) {
        if !covered.iter().any(|name| name == header) {
            return Err(Refusal::Uncovered { header });
        }
    }
    if !required(headers, "Host")?
        .trim()
        .eq_ignore_ascii_case(addressed.audience)
    {
        return Err(Refusal::Misdirected);
    }
    let date = required(headers, DATE)?;
    let at = jiff::fmt::rfc2822::parse(date)
        .map_err(|_| Refusal::Malformed { header: DATE })?
        .timestamp();
    if now.duration_since(at).abs() > bounds.replay_window {
        return Err(Refusal::Stale {
            window: bounds.replay_window,
        });
    }
    if digested.is_some() {
        let written = required(headers, DIGEST)?;
        let digest = written
            .split(',')
            .find_map(|entry| {
                let (algorithm, value) = entry.trim().split_once('=')?;
                algorithm.eq_ignore_ascii_case("SHA-256").then_some(value)
            })
            .ok_or(Refusal::Malformed { header: DIGEST })?;
        let sent = crate::activity::body_sha256(body);
        if sent != digest {
            return Err(Refusal::Unmatched { header: DIGEST });
        }
    }
    let mut lines = Vec::with_capacity(covered.len());
    for name in &covered {
        let value = match name.as_str() {
            TARGET => Some(addressed.target),
            pseudo if pseudo.starts_with('(') => None,
            name => header_of(headers, name),
        }
        .ok_or(Refusal::Malformed { header: SIGNATURE })?;
        lines.push(format!("{name}: {}", value.trim()));
    }
    Ok(Claim {
        message: lines.join("\n").into_bytes(),
        delivery: encode_hex(&signature),
        signature,
        signer: signer.to_owned(),
    })
}

/// The `key="value"` pairs of a `Signature` header, each value quoted and
/// the pairs apart by commas; nothing where it is not in that form.
fn parameters(header: &str) -> Option<Vec<(&str, &str)>> {
    let mut found = Vec::new();
    let mut rest = header.trim();
    while !rest.is_empty() {
        let (key, after) = rest.split_once("=\"")?;
        let (value, after) = after.split_once('"')?;
        let key = key.trim();
        if key.is_empty() || found.iter().any(|(seen, _)| *seen == key) {
            return None;
        }
        found.push((key, value));
        rest = after.trim_start();
        match rest.strip_prefix(',') {
            Some(next) => rest = next.trim_start(),
            None if rest.is_empty() => {}
            None => return None,
        }
    }
    (!found.is_empty()).then_some(found)
}

/// The DER of the RSA public key an ActivityPub actor publishes as a PEM
/// `PUBLIC KEY`, as PKCS #1 holds it; nothing where it is not one.
#[must_use]
pub fn actor_public_key(text: &str) -> Option<Vec<u8>> {
    let block = pem::unarmour(text)
        .ok()
        .filter(|block| block.label() == PUBLIC_KEY)?;
    PublicKey::from_spki(block.der()).ok()?.to_pkcs1()
}

#[cfg(test)]
mod tests;
