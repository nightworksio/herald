//! herald's records kept one row per record in Cloudflare D1 (ADR-0005),
//! reached through the Worker's binding.
//!
//! Each write names the version it replaces, and a batch D1 runs as one
//! transaction changes the row only where it still has that version: that
//! is the compare-and-set.

mod kind;

pub use kind::D1Kind;

use herald_core::{SecretRef, TokenHash};
use schemars::JsonSchema;
use serde::Deserialize;

/// The binding a Worker reaches its D1 database through where the options
/// name none.
pub const BINDING: &str = "HERALD_DB";

/// The d1 store's options in `herald.toml` (ADR-0006).
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StoreOptions {
    /// The Worker's binding to the database, as `wrangler.toml` names it;
    /// `HERALD_DB` where absent.
    pub binding: Option<String>,
    /// The secret holding a key to seal every record with, such as
    /// `HERALD_STORE_KEY`, so a record herald did not seal reads as corrupt
    /// (ADR-0005); records are not sealed where absent.
    pub key: Option<SecretRef>,
    /// The SHA-256 of each token the Worker's store endpoint,
    /// `/herald/store`, takes, written `sha256:` and 64 lowercase hex
    /// digits, as `herald token store` prints it, each sent as
    /// `Authorization: Bearer <token>`: whoever holds one runs the
    /// statements herald keeps its records with there, so reads and writes
    /// every record the store keeps, sealed ones as sealed (ADR-0119). A
    /// token is rotated by adding the new one before the old one is
    /// removed. With none, the Worker serves no store endpoint.
    #[serde(default)]
    pub tokens: Vec<TokenHash>,
    /// The secret holding a token of `tokens`, which the CLI presents at
    /// the Worker's store endpoint to reach the store from anywhere but the
    /// Worker (ADR-0119); `HERALD_STORE_TOKEN` where absent.
    pub token: Option<SecretRef>,
}

impl StoreOptions {
    /// The binding the database is reached through.
    #[must_use]
    pub fn binding(&self) -> &str {
        self.binding.as_deref().unwrap_or(BINDING)
    }

    /// The secret holding the store token the CLI presents.
    #[must_use]
    pub fn token(&self) -> &str {
        self.token
            .as_ref()
            .map_or(herald_kinds::STORE_TOKEN, |token| token.secret.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_binding_and_token_are_the_ones_named_or_else_herald_s() {
        let defaults = StoreOptions::default();
        assert_eq!(
            (defaults.binding(), defaults.token()),
            ("HERALD_DB", "HERALD_STORE_TOKEN")
        );
        let named: StoreOptions =
            serde_json::from_str(r#"{"binding": "DB", "token": {"secret": "WORKER_TOKEN"}}"#)
                .unwrap();
        assert_eq!((named.binding(), named.token()), ("DB", "WORKER_TOKEN"));
    }
}
