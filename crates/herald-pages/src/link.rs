//! A link to the page: when it ends, and a signature over that under the
//! page's own key, carried in its query.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::{SignedDuration, Timestamp};

/// What a link's signature is made for, before the second it ends.
pub const LINK_PURPOSE: &str = "herald status page until ";

/// How long a link lasts from when it is made.
pub const LINK_LASTS: SignedDuration = SignedDuration::from_mins(15);

/// The query key naming when a link ends.
const UNTIL: &str = "until";

/// The query key holding a link's signature.
const SIGNATURE: &str = "signature";

/// A link to the page, as its query carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// When it ends.
    pub until: Timestamp,
    /// Its signature over [`Link::signed`].
    pub signature: Vec<u8>,
}

impl Link {
    /// What a link ending at `until` is signed over.
    #[must_use]
    pub fn signed(until: Timestamp) -> Vec<u8> {
        format!("{LINK_PURPOSE}{}", until.as_second()).into_bytes()
    }

    /// The link's query, without its `?`.
    #[must_use]
    pub fn query(&self) -> String {
        format!(
            "{UNTIL}={}&{SIGNATURE}={}",
            self.until.as_second(),
            URL_SAFE_NO_PAD.encode(&self.signature)
        )
    }

    /// The link `query` carries, where it carries one.
    #[must_use]
    pub fn parse(query: &str) -> Option<Self> {
        let mut until = None;
        let mut signature = None;
        for pair in query.split('&') {
            match pair.split_once('=') {
                Some((UNTIL, value)) if until.is_none() => {
                    until = Some(Timestamp::from_second(value.parse().ok()?).ok()?);
                }
                Some((SIGNATURE, value)) if signature.is_none() => {
                    signature = Some(URL_SAFE_NO_PAD.decode(value).ok()?);
                }
                _ => return None,
            }
        }
        Some(Self {
            until: until?,
            signature: signature?,
        })
    }

    /// Whether it is still good at `now`, where links last `lasts`: it ends
    /// after `now`, and no later than `lasts` from it.
    #[must_use]
    pub fn fresh(&self, now: Timestamp, lasts: SignedDuration) -> bool {
        self.until > now
            && now
                .checked_add(lasts)
                .is_ok_and(|latest| self.until <= latest)
    }
}
