use std::fmt::{self, Write as _};
use std::str::FromStr;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

const DOMAIN: &[u8] = b"herald/key/v1\0";
/// What a revision's key is derived under, apart from every announcement's.
const REVISED: &[u8] = b"herald/revised/v1\0";
/// What a decision's key is derived under, apart from every announcement's.
const DECIDED: &[u8] = b"herald/decided/v1\0";
/// How many hex digits a SHA-256 digest is written in.
pub const SHA256_HEX_DIGITS: usize = 64;

/// A route's stable id, as the config names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RouteId(String);

impl RouteId {
    /// The route id `id`.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What makes an event that event, stable across reruns and polls.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Identity(String);

impl Identity {
    /// The identity `identity`.
    #[must_use]
    pub fn new(identity: impl Into<String>) -> Self {
        Self(identity.into())
    }

    /// The identity as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The never-twice key of one announcement, displayed in lowercase hex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key([u8; 32]);

impl Key {
    /// The key of the announcement `route` makes of the event `identity`.
    #[must_use]
    pub fn derive(route: &RouteId, identity: &Identity) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(DOMAIN);
        for part in [route.as_str(), identity.as_str()] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        Self(hasher.finalize().into())
    }

    /// The key of the decision `task` made of `subject` shown as `input`
    /// (ADR-0057): another input, as a changed pull request gives, is
    /// another decision.
    #[must_use]
    pub fn decided(task: &str, subject: &str, input: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(DECIDED);
        for part in [task, subject, input] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        Self(hasher.finalize().into())
    }

    /// The key of the revision whose digest is `revision` of the
    /// announcement this keys: what keeps its updates apart from its first
    /// deliveries.
    #[must_use]
    pub fn revised(&self, revision: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(REVISED);
        hasher.update(self.0);
        hasher.update(revision.as_bytes());
        Self(hasher.finalize().into())
    }

    /// The key's bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex(&self.0))
    }
}

/// `bytes` in lowercase hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The bytes `text` spells in hex, in either case; nothing where it spells
/// none.
#[must_use]
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .filter(|pair| pair.bytes().all(|byte| byte.is_ascii_hexdigit()))
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect()
}

/// The SHA-256 of `text`, in lowercase hex: what identifies a thing that
/// names itself nowhere else.
#[must_use]
pub fn digest(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// The PKCE challenge of `verifier`: its SHA-256 in base64url without
/// padding, the S256 method (RFC 7636 §4.2).
#[must_use]
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// A text that is not a key: anything but 64 lowercase hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAKey;

impl fmt::Display for NotAKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a key is 64 lowercase hex digits")
    }
}

impl FromStr for Key {
    type Err = NotAKey;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let lowercase = text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if !lowercase || text.len() != SHA256_HEX_DIGITS {
            return Err(NotAKey);
        }
        unhex(text)
            .and_then(|bytes| bytes.try_into().ok())
            .map(Self)
            .ok_or(NotAKey)
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pkce_challenge_is_the_verifier_s_sha_256_in_base64url() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    fn key(route: &str, identity: &str) -> Key {
        Key::derive(&RouteId::new(route), &Identity::new(identity))
    }

    #[test]
    fn a_digest_is_the_sha_256_of_the_text_in_hex() {
        assert_eq!(
            digest("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_key_is_the_sha256_of_the_domain_and_both_length_prefixed_parts() {
        assert_eq!(
            key("php-mutation-gate-releases", "github.com/1066469473/v0.1.0").to_string(),
            "da765393824b2f92d4e0df694048a62b994615c2ca027d5a69263e41b6828159"
        );
    }

    #[test]
    fn a_revision_s_key_is_the_sha256_of_its_domain_the_key_and_the_revision() {
        assert_eq!(
            key("route", "identity").revised("r2").to_string(),
            "e6e7c8fd0f232ab91e4398cc28f61961e29e1f08b829c9f3dd0bc0cdaf645a07"
        );
    }

    #[test]
    fn the_same_route_and_identity_give_the_same_key() {
        assert_eq!(key("route", "identity"), key("route", "identity"));
    }

    #[test]
    fn moving_bytes_between_the_route_and_the_identity_changes_the_key() {
        assert_ne!(key("ab", "c"), key("a", "bc"));
    }

    #[test]
    fn another_route_or_identity_gives_another_key() {
        assert_ne!(key("route", "identity"), key("other", "identity"));
        assert_ne!(key("route", "identity"), key("route", "other"));
    }

    #[test]
    fn a_key_hands_out_the_bytes_it_displays() {
        let key = key("route", "identity");
        assert_eq!(hex(key.as_bytes()), key.to_string());
    }

    #[test]
    fn a_key_reads_back_from_its_hex() {
        let key = key("route", "identity");
        assert_eq!(key.to_string().parse::<Key>(), Ok(key));
    }

    #[test]
    fn anything_but_64_lowercase_hex_digits_is_not_a_key() {
        let hex = key("route", "identity").to_string();
        for text in [
            String::new(),
            hex[..63].to_owned(),
            format!("{hex}0"),
            format!("{hex}00"),
            hex.to_uppercase(),
            hex.replacen(&hex[..1], "g", 1),
        ] {
            assert_eq!(text.parse::<Key>(), Err(NotAKey), "{text}");
        }
        assert_eq!(NotAKey.to_string(), "a key is 64 lowercase hex digits");
    }

    #[test]
    fn a_key_serialises_as_its_hex() {
        let key = key("route", "identity");
        let json = serde_json::to_string(&key).unwrap();
        assert_eq!(json, format!("\"{key}\""));
        assert_eq!(serde_json::from_str::<Key>(&json).unwrap(), key);
        assert!(serde_json::from_str::<Key>("\"nope\"").is_err());
    }

    #[test]
    fn the_route_and_the_identity_keep_what_they_were_given() {
        assert_eq!(RouteId::new("route").as_str(), "route");
        assert_eq!(Identity::new("identity").as_str(), "identity");
    }
}
