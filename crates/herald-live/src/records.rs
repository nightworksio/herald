//! herald's record format, written apart from herald's own code so a check
//! can seed a store as an earlier herald left it: a ledger entry kept at
//! version 1, sealed with a store's key, and the files herald 0.3.1 kept it in
//! on a GitLab branch (ADR-0005, ADR-0156).

use std::fmt::Write as _;

use lunarlight_crypto::encode_base64;
use ring::digest::{SHA256, digest};
use ring::hmac;
use serde_json::{Value, json};

/// The directory every ledger entry is kept under.
pub(crate) const LEDGER: &str = "ledger";
/// The file whose presence says a record is on a GitLab branch.
const BORN: &str = "born";

/// A key of the check's own: the SHA-256 of `seed`, in lowercase hex, as
/// herald writes a key.
pub(crate) fn key(seed: &str) -> String {
    hex(digest(&SHA256, seed.as_bytes()).as_ref())
}

/// `bytes` in lowercase hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Where the ledger entry of `key` is kept.
pub(crate) fn entry_path(key: &str) -> String {
    format!("{LEDGER}/{key}.json")
}

/// The ledger entry of `key`, never claimed, as a store keeps it at
/// version 1.
pub(crate) fn entry(key: &str) -> Vec<u8> {
    json!({
        "version": 1,
        "record": { "key": key, "records": [], "lease": null },
    })
    .to_string()
    .into_bytes()
}

/// `bytes`, the record at `path`, sealed with the store key `key`: an
/// HMAC-SHA256 over the path, a zero byte and the record.
pub(crate) fn sealed(key: &str, path: &str, bytes: &[u8]) -> Vec<u8> {
    let signing = hmac::Key::new(hmac::HMAC_SHA256, key.as_bytes());
    let mut context = hmac::Context::with_key(&signing);
    context.update(path.as_bytes());
    context.update(&[0]);
    context.update(bytes);
    json!({
        "record": String::from_utf8_lossy(bytes),
        "seal": encode_base64(context.sign().as_ref()),
    })
    .to_string()
    .into_bytes()
}

/// Whether `files`, the entries of a branch's tree, hold a record as herald
/// keeps one: the file `value` of a directory of its own.
pub(crate) fn kept(files: &[Value]) -> bool {
    files
        .iter()
        .filter_map(|file| file.get("path").and_then(Value::as_str))
        .any(|path| path.ends_with("/value"))
}

/// The commit actions an earlier herald wrote `bytes` with as version
/// `version` of the record at `path` on a GitLab branch, and its born file
/// where it is the first.
pub(crate) fn written(path: &str, version: u64, bytes: &[u8]) -> Vec<Value> {
    let create = |file: String, bytes: &[u8]| json!({ "action": "create", "file_path": file, "content": encode_base64(bytes), "encoding": "base64" });
    let mut actions = vec![create(format!("{path}/{version}"), bytes)];
    match version.checked_sub(1).filter(|before| *before > 0) {
        Some(before) => {
            actions.push(json!({ "action": "delete", "file_path": format!("{path}/{before}") }));
        }
        None => actions.insert(0, create(format!("{path}/{BORN}"), b"")),
    }
    actions
}

#[cfg(test)]
mod tests {
    use lunarlight_crypto::decode_base64;

    use super::*;

    #[test]
    fn hex_is_lowercase_and_padded() {
        assert_eq!(hex(&[0, 10, 255]), "000aff");
    }

    #[test]
    fn a_key_is_sixty_four_hex_digits() {
        let made = key("seed");
        assert_eq!(made.len(), 64);
        assert!(
            made.bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        );
        assert_ne!(made, key("other"));
        assert_eq!(entry_path(&made), format!("ledger/{made}.json"));
    }

    #[test]
    fn an_entry_is_kept_at_version_one_and_sealed_over_its_path() {
        let kept: Value = serde_json::from_slice(&entry("ab")).unwrap();
        assert_eq!(kept["version"], 1);
        assert_eq!(kept["record"]["key"], "ab");
        assert_eq!(kept["record"]["records"], json!([]));
        let bytes = entry("ab");
        let sealed: Value = serde_json::from_slice(&sealed("k", "ledger/ab.json", &bytes)).unwrap();
        assert_eq!(sealed["record"], String::from_utf8(bytes.clone()).unwrap());
        let seal = decode_base64(sealed["seal"].as_str().unwrap()).unwrap();
        let signing = hmac::Key::new(hmac::HMAC_SHA256, b"k");
        let over = |path: &str| [path.as_bytes(), &[0], &bytes].concat();
        assert!(hmac::verify(&signing, &over("ledger/ab.json"), &seal).is_ok());
        assert!(hmac::verify(&signing, &over("ledger/ac.json"), &seal).is_err());
    }

    #[test]
    fn a_tree_holds_a_record_where_it_holds_a_value() {
        let file = |path: &str| json!({ "path": path });
        assert!(kept(&[file("README.md"), file("_ledger/_ab%2Ejson/value")]));
        assert!(!kept(&[file("README.md"), file("ledger/ab.json/1")]));
    }

    #[test]
    fn a_first_version_is_written_with_its_born_file_and_a_later_one_replaces_the_one_before() {
        let first = written("ledger/ab.json", 1, b"x");
        assert_eq!(first.len(), 2);
        assert_eq!(first[0]["file_path"], "ledger/ab.json/born");
        assert_eq!(first[0]["content"], "");
        assert_eq!(first[1]["file_path"], "ledger/ab.json/1");
        assert_eq!(first[1]["content"], encode_base64(b"x"));
        let second = written("ledger/ab.json", 2, b"y");
        assert_eq!(second.len(), 2);
        assert_eq!(second[0]["file_path"], "ledger/ab.json/2");
        assert_eq!(
            second[1],
            json!({ "action": "delete", "file_path": "ledger/ab.json/1" })
        );
    }
}
