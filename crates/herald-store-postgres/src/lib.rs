//! herald's records kept one row per record in a Postgres database
//! (ADR-0005), for the CLI, the Lambda and the container.
//!
//! Each write names the version it replaces, and a transaction changes the
//! row only where it still has that version, which a concurrent writer's
//! row lock makes it wait to see: that is the compare-and-set.

mod kind;

pub use kind::PostgresKind;

use herald_core::{Duration, SecretRef};
use jiff::SignedDuration;
use schemars::JsonSchema;
use serde::Deserialize;

/// How long making a connection may take where the options name no time.
pub const CONNECT_TIMEOUT: SignedDuration = SignedDuration::from_secs(10);

/// How long one statement may run where the options name no time.
pub const STATEMENT_TIMEOUT: SignedDuration = SignedDuration::from_secs(30);

/// How long any answer of the database is waited for where the options
/// name no time.
pub const ANSWER_TIMEOUT: SignedDuration = SignedDuration::from_mins(5);

/// The longest timeout the options may name: 2³¹ − 1 milliseconds, about
/// 24.8 days, the most a statement timeout of Postgres holds, to which
/// Lunarlight's Postgres store holds every one of its timeouts.
pub const MOST_TIMEOUT: SignedDuration = SignedDuration::from_millis(2_147_483_647);

/// The postgres store's options in `herald.toml` (ADR-0006).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StoreOptions {
    /// The secret holding the database's connection URL, such as
    /// `postgres://herald:…@db.example/herald`. herald reaches it over TLS
    /// unless the URL sets `sslmode=disable`.
    pub url: SecretRef,
    /// How long making a connection may take; 10s where absent, and at
    /// most 2147483647ms, the longest Postgres holds.
    pub connect_timeout: Option<Duration>,
    /// How long one statement may run before the database cancels it; 30s
    /// where absent, and at most 2147483647ms, the longest Postgres holds.
    pub statement_timeout: Option<Duration>,
    /// How long herald waits for any answer of the database before it
    /// gives the connection up as closed with nothing said, and makes it
    /// again for the next transaction; 5m where absent, and at most
    /// 2147483647ms, the longest Postgres holds. herald's own client and
    /// Node.js's wait so; Spin's host is not given it.
    pub answer_timeout: Option<Duration>,
    /// The secret holding a key to seal every record with, such as
    /// `HERALD_STORE_KEY`, so a record herald did not seal reads as corrupt
    /// (ADR-0005); records are not sealed where absent.
    pub key: Option<SecretRef>,
}

impl StoreOptions {
    /// How long making a connection may take.
    #[must_use]
    pub fn connect_timeout(&self) -> SignedDuration {
        self.connect_timeout
            .map_or(CONNECT_TIMEOUT, |Duration(timeout)| timeout)
    }

    /// How long one statement may run before the database cancels it.
    #[must_use]
    pub fn statement_timeout(&self) -> SignedDuration {
        self.statement_timeout
            .map_or(STATEMENT_TIMEOUT, |Duration(timeout)| timeout)
    }

    /// How long any answer of the database is waited for.
    #[must_use]
    pub fn answer_timeout(&self) -> SignedDuration {
        self.answer_timeout
            .map_or(ANSWER_TIMEOUT, |Duration(timeout)| timeout)
    }

    /// The first of its timeouts, by its key, that is longer than
    /// [`MOST_TIMEOUT`], and why it is refused.
    #[must_use]
    pub fn overlong(&self) -> Option<(&'static str, String)> {
        [
            ("connect_timeout", self.connect_timeout),
            ("statement_timeout", self.statement_timeout),
            ("answer_timeout", self.answer_timeout),
        ]
        .into_iter()
        .find_map(|(key, timeout)| {
            let timeout = timeout.filter(|Duration(timeout)| *timeout > MOST_TIMEOUT)?;
            Some((
                key,
                format!(
                    "{} is longer than Postgres holds: a timeout is at most {}",
                    timeout.written(),
                    Duration(MOST_TIMEOUT).written()
                ),
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timeouts_are_the_ones_named_or_else_ten_and_thirty_seconds_and_five_minutes() {
        let url = SecretRef {
            secret: "HERALD_POSTGRES_URL".to_owned(),
        };
        let unnamed = StoreOptions {
            key: None,
            url: url.clone(),
            connect_timeout: None,
            statement_timeout: None,
            answer_timeout: None,
        };
        assert_eq!(unnamed.connect_timeout(), CONNECT_TIMEOUT);
        assert_eq!(unnamed.statement_timeout(), STATEMENT_TIMEOUT);
        assert_eq!(unnamed.answer_timeout(), ANSWER_TIMEOUT);
        let named = StoreOptions {
            key: None,
            url,
            connect_timeout: Some(Duration(SignedDuration::from_secs(3))),
            statement_timeout: Some(Duration(SignedDuration::from_secs(4))),
            answer_timeout: Some(Duration(SignedDuration::from_mins(1))),
        };
        assert_eq!(named.connect_timeout(), SignedDuration::from_secs(3));
        assert_eq!(named.statement_timeout(), SignedDuration::from_secs(4));
        assert_eq!(named.answer_timeout(), SignedDuration::from_mins(1));
    }
}
