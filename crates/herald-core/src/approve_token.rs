//! A person's GitLab Approve token, kept sealed under its source's approve
//! key, one record per source and person (ADR-0110).

use std::fmt;

use jiff::Timestamp;
use lunarlight_crypto::{decode_base64, encode_base64, encode_base64url};
use lunarlight_http::form::{Form, Limits};
use serde::{Deserialize, Serialize};

/// Whose Approve token a record keeps: a source's, and a person's of
/// `[people]`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproveTokenKey {
    /// The source's name.
    pub source: String,
    /// The person's name in `[people]`.
    pub person: String,
}

impl fmt::Display for ApproveTokenKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.source, self.person)
    }
}

/// A person's Approve token, sealed, with when it was stored and, where its
/// source reads it, when it expires.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproveToken {
    /// Whose it is.
    pub key: ApproveTokenKey,
    /// The token, sealed, as base64.
    pub sealed: String,
    /// When it was stored.
    pub stored: Timestamp,
    /// When GitLab says it expires, where its source reads that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<Timestamp>,
    /// The id of the GitLab user GitLab says it is of, where its source
    /// reads that; its sealing is bound to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<u64>,
}

impl ApproveToken {
    /// `key`'s token sealed as `sealed`, stored at `stored`, expiring at
    /// `expires` and of the GitLab user `owner` where those were read.
    #[must_use]
    pub fn new(
        key: ApproveTokenKey,
        sealed: &[u8],
        stored: Timestamp,
        (expires, owner): (Option<Timestamp>, Option<u64>),
    ) -> Self {
        Self {
            key,
            sealed: encode_base64(sealed),
            stored,
            expires,
            owner,
        }
    }

    /// The sealed token's bytes, where they are base64.
    #[must_use]
    pub fn sealed_bytes(&self) -> Option<Vec<u8>> {
        decode_base64(&self.sealed)
    }

    /// What the sealing of `key`'s token of the GitLab user `owner` is
    /// bound to: its source, its person and that user, so a sealed token
    /// moved to another record, or given another owner, does not open.
    #[must_use]
    pub fn bound(key: &ApproveTokenKey, owner: Option<u64>) -> String {
        match owner {
            Some(owner) => format!("{}|{}|{owner}", key.source, key.person),
            None => format!("{}|{}", key.source, key.person),
        }
    }
}

/// The capability a hand-over page's address carries, drawn as `bytes`:
/// base64url without padding.
#[must_use]
pub fn hand_over_capability(bytes: &[u8]) -> String {
    encode_base64url(bytes)
}

/// The token a hand-over page's form posts in `body`, its `token` field
/// URL-decoded; none where it names none.
#[must_use]
pub fn handed_token(body: &[u8]) -> Option<String> {
    form_field(body, "token")
}

/// The first value a URL-encoded form or query `body` gives `named`,
/// URL-decoded, as Lunarlight's [`Form`] reads it within its own limits;
/// none where it gives none, or is longer or holds more fields than those.
#[must_use]
pub fn form_field(body: &[u8], named: &str) -> Option<String> {
    Form::read(body, Limits::new())
        .ok()?
        .all(named)
        .next()
        .map(|value| value.expose().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_token_keeps_its_sealed_bytes_in_base64_bound_to_its_source_and_person() {
        let key = ApproveTokenKey {
            source: "gitlab".to_owned(),
            person: "ada".to_owned(),
        };
        assert_eq!(key.to_string(), "gitlab/ada");
        assert_eq!(ApproveToken::bound(&key, None), "gitlab|ada");
        assert_eq!(ApproveToken::bound(&key, Some(42)), "gitlab|ada|42");
        let kept = ApproveToken::new(key, b"\x00sealed", Timestamp::UNIX_EPOCH, (None, None));
        assert_eq!(kept.sealed, "AHNlYWxlZA==");
        assert_eq!(kept.sealed_bytes(), Some(b"\x00sealed".to_vec()));
        let unread = ApproveToken {
            sealed: "not base64!".to_owned(),
            ..kept
        };
        assert_eq!(unread.sealed_bytes(), None);
        assert_eq!(hand_over_capability(&[0xfb, 0xff]), "-_8");
        assert_eq!(
            handed_token(b"other=1&token=a%2Bb+c").as_deref(),
            Some("a+b c")
        );
        assert_eq!(handed_token(b"other=1"), None);
    }
}
