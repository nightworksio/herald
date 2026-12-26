use std::fmt;
use std::num::NonZeroUsize;

use herald_core::{Address, SecretRef, Size};
use herald_wire::{PARSE_LIMIT, Reading};
use serde::de::{self, MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer};

/// The names of a query's parameters that carry a credential, in any case.
const CREDENTIALS: [&str; 11] = [
    "token",
    "feed_token",
    "private_token",
    "access_token",
    "api_key",
    "key",
    "secret",
    "password",
    "auth",
    "sig",
    "signature",
];

/// What the doctor says of a feed whose written URL carries a credential.
pub(crate) const CREDENTIAL_NOTE: &str = "its URL carries a credential in its query or before its host, which the config holds in clear; give url as { secret = \"NAME\" }, so the URL is sent as a secret and printed nowhere";

/// Where a feed is read: its URL as the config writes it, or the secret
/// that holds it.
#[derive(Debug, Clone, PartialEq, Eq, schemars::JsonSchema)]
#[schemars(untagged)]
pub enum FeedUrl {
    /// The feed's URL, RSS 2.0, Atom 1.0 or JSON Feed 1.1.
    Plain(String),
    /// The secret holding the feed's URL, for a URL that carries a credential.
    Secret(SecretRef),
}

impl Default for FeedUrl {
    fn default() -> Self {
        Self::Plain(String::new())
    }
}

impl From<&str> for FeedUrl {
    fn from(url: &str) -> Self {
        Self::Plain(url.to_owned())
    }
}

impl FeedUrl {
    /// The secret holding the URL, where a secret does.
    #[must_use]
    pub const fn secret(&self) -> Option<&SecretRef> {
        match self {
            Self::Plain(_) => None,
            Self::Secret(secret) => Some(secret),
        }
    }

    /// Whether the URL, where the config writes it, carries a credential:
    /// a user or password before its host, or a query parameter named for
    /// one.
    #[must_use]
    pub fn carries_credential(&self) -> bool {
        let Self::Plain(url) = self else {
            return false;
        };
        Address::parse(url.trim()).is_some_and(|address| {
            address.names_a_user()
                || address.query_pairs().iter().any(|(name, _)| {
                    CREDENTIALS
                        .iter()
                        .any(|credential| name.eq_ignore_ascii_case(credential))
                })
        })
    }
}

/// How a feed's URL is written.
const URL_FORM: &str = "the feed's URL, or { secret = \"NAME\" } naming the secret that holds it";

struct UrlVisitor;

impl<'de> Visitor<'de> for UrlVisitor {
    type Value = FeedUrl;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(URL_FORM)
    }

    fn visit_str<E: de::Error>(self, url: &str) -> Result<FeedUrl, E> {
        Ok(FeedUrl::Plain(url.to_owned()))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<FeedUrl, A::Error> {
        SecretRef::deserialize(MapAccessDeserializer::new(map)).map(FeedUrl::Secret)
    }
}

impl<'de> Deserialize<'de> for FeedUrl {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UrlVisitor)
    }
}

/// A feed source's options in `herald.toml` (ADR-0006).
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FeedOptions {
    /// The feed's URL, RSS 2.0, Atom 1.0 or JSON Feed 1.1; or `{ secret =
    /// "NAME" }`, the secret holding it, for a URL that carries a
    /// credential, such as a private feed's token: sent as a secret, and
    /// printed nowhere. A feed read from a secret claims no project in the
    /// config, as its host is known only once the secret is read. No part
    /// of its URL (the URL itself, each query value, each query name of at
    /// least 8 bytes or with no value, its user, its password, its
    /// fragment, and its path as `guard_path` says) is in anything its
    /// entries show: a link holding one shows its origin, and a title or
    /// body holding one is not shown; where a value, a name with no value,
    /// the user, the password or the fragment is shorter than 8 bytes,
    /// every link shows its origin alone and no title or body is shown
    /// (ADR-0003).
    #[schemars(example = "https://example.org/feed.xml")]
    pub url: FeedUrl,
    /// How many of the newest entries the first poll announces; none where
    /// absent (ADR-0003).
    #[serde(default)]
    pub backfill: usize,
    /// How many of the newest entries one poll reads; 30 where absent.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub page: Option<NonZeroUsize>,
    /// How many identities the cursor remembers, newest first; 500 where
    /// absent, and at least `page`.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub remembered: Option<NonZeroUsize>,
    /// The most of an answer parsed; "4MiB" where absent, and at most four
    /// times that.
    pub parse: Option<Size>,
    /// Whether the path of a URL a secret holds is guarded whole, as a
    /// secret may be held there: the path, and each segment of it and each
    /// part of a segment up to one of its dots of at least 8 bytes, kept
    /// out of everything its entries show; true where absent. `false` says
    /// the path is only the feed's address, its credential in its query,
    /// as a GitLab or GitHub repository's feed authenticated by
    /// `?feed_token=` or `?token=` is, whose entries link under its path:
    /// then only a part of the path that looks like a token, of at least 8
    /// bytes holding a letter and a digit or of at least 20, is guarded, so
    /// a repository or user named like one, such as `project2024`, still
    /// shows no title, body or whole link. A secret in the path is told
    /// only where it is at least 8 bytes long (ADR-0003).
    pub guard_path: Option<bool>,
}

impl FeedOptions {
    /// Whether the options are sound.
    ///
    /// # Errors
    ///
    /// When `url`, where the config writes it, is not a web address or is
    /// given `guard_path`.
    pub fn check(&self) -> Result<(), String> {
        match &self.url {
            FeedUrl::Plain(url) if !herald_core::web_url(url) => Err(format!(
                "{} is not a web address; give the feed's https:// URL",
herald_core::quoted_url(url)
            )),
            FeedUrl::Plain(_) if self.guard_path.is_some() => Err(
                "guard_path guards the path of a URL a secret holds, and url is written in the config; remove guard_path, or give url as { secret = \"NAME\" }".to_owned(),
            ),
            FeedUrl::Plain(_) | FeedUrl::Secret(_) => self.reading().check(PARSE_LIMIT),
        }
    }

    /// How a poll of the feed reads.
    #[must_use]
    pub fn reading(&self) -> Reading {
        Reading::of(self.page, self.remembered, self.parse, PARSE_LIMIT)
    }
}
