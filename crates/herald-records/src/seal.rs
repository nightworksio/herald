use herald_ports::StoreError;
use lunarlight_crypto::{Hash, SharedKey, hmac, hmac_holds};
use lunarlight_crypto::{decode_base64, encode_base64};
use lunarlight_secret::Secret;
use serde::{Deserialize, Serialize};

/// The hash every seal is an HMAC over.
const HASH: Hash = Hash::Sha256;

/// A record as a sealed store keeps it: its bytes as text, and their seal.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed {
    record: String,
    seal: String,
}

/// Whether `bytes` have the shape of a sealed record, whatever key sealed
/// it: a record another key sealed is one herald kept.
pub(crate) fn sealing(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Sealed>(bytes).is_ok()
}

/// The key a store seals every record with (ADR-0005): an HMAC-SHA256 over
/// the record's path and bytes, so a record written by anyone without the
/// key, or moved to another path, reads as corrupt.
#[derive(Debug, Clone)]
pub struct Seal(Secret<String>);

fn unsealed(path: &str) -> StoreError {
    StoreError::corrupt(format_args!("{path} is not sealed by this store's key"))
}

impl Seal {
    /// Records sealed with `key`.
    #[must_use]
    pub const fn new(key: Secret<String>) -> Self {
        Self(key)
    }

    /// The key, where it is one: no key is empty.
    fn key(&self) -> Option<SharedKey> {
        SharedKey::from_text(&self.0).ok()
    }

    /// What is sealed of the record at `path` that `bytes` hold: the path,
    /// a zero byte, and the bytes.
    fn message(path: &str, bytes: &[u8]) -> Vec<u8> {
        [path.as_bytes(), &[0], bytes].concat()
    }

    /// `bytes`, the record at `path`, sealed.
    pub(crate) fn sealed(&self, path: &str, bytes: &[u8]) -> Vec<u8> {
        let seal = self
            .key()
            .map(|key| encode_base64(&hmac(&key, HASH, &Self::message(path, bytes))))
            .unwrap_or_default();
        let sealed = Sealed {
            record: String::from_utf8_lossy(bytes).into_owned(),
            seal,
        };
        serde_json::to_vec(&sealed).unwrap_or_default()
    }

    /// The record at `path` that `bytes` hold sealed.
    ///
    /// # Errors
    ///
    /// Where `bytes` hold no sealed record, or its seal is not this key's
    /// over `path` and the record.
    pub(crate) fn opened(&self, path: &str, bytes: &[u8]) -> Result<Vec<u8>, StoreError> {
        let sealed: Sealed = serde_json::from_slice(bytes).map_err(|_| unsealed(path))?;
        let seal = decode_base64(&sealed.seal).ok_or_else(|| unsealed(path))?;
        let record = sealed.record.into_bytes();
        self.key()
            .filter(|key| hmac_holds(key, HASH, &Self::message(path, &record), &seal))
            .map(|_| record)
            .ok_or_else(|| unsealed(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seal(key: &str) -> Seal {
        Seal::new(Secret::named("HERALD_STORE_KEY", key))
    }

    #[test]
    fn what_any_key_sealed_has_the_shape_of_a_sealed_record_and_nothing_else_does() {
        assert!(sealing(&seal("any").sealed("ledger/a.json", b"{}")));
        assert!(sealing(br#"{"record":"{}","seal":"not base64!"}"#));
        for other in [
            &b""[..],
            b"[]",
            b"{\"version\":1}",
            br#"{"record":"{}"}"#,
            br#"{"record":"{}","seal":"","more":1}"#,
        ] {
            assert!(!sealing(other), "{}", String::from_utf8_lossy(other));
        }
    }

    #[test]
    fn a_sealed_record_opens_under_its_key_at_its_path_alone() {
        let sealed = seal("k").sealed("ledger/a.json", b"{\"version\":1}");
        assert_eq!(
            seal("k").opened("ledger/a.json", &sealed),
            Ok(b"{\"version\":1}".to_vec())
        );
        let refused = |path: &str| Err(unsealed(path));
        assert_eq!(
            seal("other").opened("ledger/a.json", &sealed),
            refused("ledger/a.json")
        );
        assert_eq!(
            seal("k").opened("ledger/b.json", &sealed),
            refused("ledger/b.json")
        );
        assert_eq!(
            seal("k").opened("ledger/a.json", b"{\"version\":1}"),
            refused("ledger/a.json")
        );
        let forged = String::from_utf8(sealed)
            .unwrap()
            .replace("{\\\"version\\\":1}", "{\\\"version\\\":2}");
        assert_eq!(
            seal("k").opened("ledger/a.json", forged.as_bytes()),
            refused("ledger/a.json")
        );
        let unreadable = br#"{"record":"{}","seal":"not base64!"}"#;
        assert_eq!(
            seal("k").opened("ledger/a.json", unreadable),
            refused("ledger/a.json")
        );
        assert_eq!(
            unsealed("ledger/a.json").to_string(),
            StoreError::Corrupt {
                reason: "ledger/a.json is not sealed by this store's key".to_owned()
            }
            .to_string()
        );
    }
}
