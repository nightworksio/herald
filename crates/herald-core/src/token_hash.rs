//! A token the config keeps only the SHA-256 of, written `sha256:` and 64
//! lowercase hex digits, as `herald token` prints it (ADR-0015).

use std::fmt;

use lunarlight_token::{HASH_PREFIX, Hash};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::SHA256_HEX_DIGITS;
#[cfg(test)]
use crate::digest;

/// How the config writes a token's SHA-256 before its hex digits.
pub const TOKEN_PREFIX: &str = HASH_PREFIX;

/// The hex digits of the token's SHA-256 `written` names, where it is
/// written `sha256:` and 64 lowercase hex digits.
#[must_use]
pub fn token_hash(written: &str) -> Option<&str> {
    Hash::read(written).ok()?;
    written.strip_prefix(TOKEN_PREFIX)
}

/// A token's SHA-256, as a `tokens` list of the config holds it.
#[derive(Clone, PartialEq, Eq)]
pub struct TokenHash(Hash);

impl TokenHash {
    /// The hash `written` names, where it is written `sha256:` and 64
    /// lowercase hex digits.
    #[must_use]
    pub fn new(written: &str) -> Option<Self> {
        Hash::read(written).ok().map(Self)
    }

    /// Its hex digits.
    #[must_use]
    pub fn hex(&self) -> String {
        self.0.hex()
    }

    /// Whether `token` is the token it is the hash of, compared whatever
    /// the first difference.
    #[must_use]
    pub fn holds(&self, token: &str) -> bool {
        self.0.holds(token)
    }
}

impl fmt::Debug for TokenHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl Serialize for TokenHash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for TokenHash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let written = String::deserialize(deserializer)?;
        Self::new(&written).ok_or_else(|| {
            serde::de::Error::custom(
                "a token is written sha256: and its SHA-256 in 64 lowercase hex digits, as herald token prints it",
            )
        })
    }
}

impl schemars::JsonSchema for TokenHash {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TokenHash".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": format!("^{TOKEN_PREFIX}[0-9a-f]{{{SHA256_HEX_DIGITS}}}$")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_is_sha256_and_64_lowercase_hex_digits_and_holds_its_token_alone() {
        let written = format!("sha256:{}", digest("store-reader"));
        let hash = TokenHash::new(&written).unwrap();
        assert_eq!(hash.hex(), digest("store-reader"));
        assert!(hash.holds("store-reader"));
        assert!(!hash.holds("status-reader"));
        assert_eq!(format!("{hash:?}"), written);
        assert_eq!(
            serde_json::to_string(&hash).unwrap(),
            format!("\"{written}\"")
        );
        for unwritten in [
            digest("store-reader"),
            format!("sha256:{}", digest("store-reader").to_uppercase()),
            format!("sha256:{}", &digest("store-reader")[1..]),
            format!("md5:{}", digest("store-reader")),
        ] {
            assert_eq!(TokenHash::new(&unwritten), None, "{unwritten}");
        }
        let read: Result<TokenHash, _> = serde_json::from_str("\"sha256:00\"");
        assert!(
            read.unwrap_err()
                .to_string()
                .starts_with("a token is written sha256: and its SHA-256")
        );
    }

    #[test]
    fn a_written_hash_gives_its_hex_digits_and_anything_else_none() {
        let hex = digest("store-reader");
        assert_eq!(token_hash(&format!("sha256:{hex}")), Some(hex.as_str()));
        for unhashed in [
            "store-reader".to_owned(),
            hex.clone(),
            format!("sha256:{}", hex.to_uppercase()),
            format!("sha256:{}", &hex[1..]),
            format!("sha512:{hex}"),
        ] {
            assert_eq!(token_hash(&unhashed), None, "{unhashed}");
        }
    }

    #[test]
    fn a_hash_s_schema_is_a_string_of_sha256_and_64_lowercase_hex_digits() {
        let schema = serde_json::to_value(schemars::schema_for!(TokenHash)).unwrap();
        assert_eq!(schema["type"], "string");
        assert_eq!(schema["pattern"], "^sha256:[0-9a-f]{64}$");
    }
}
