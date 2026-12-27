//! Signatures herald made at Lunarlight ab2f7b32, read back at this pin:
//! herald's RFC 9421 requests and answers by Ed25519, and its ActivityPub
//! deliveries by RSA, over every form of URL herald signs. Each fixture
//! vector names how its URL reaches herald's signer: written by herald's
//! config through `Address`, built from a request's `Host` header, or one
//! of the two forms Lunarlight reads otherwise since that pin.

use herald_core::{Address, public_pem};
use herald_crypto::{RingSigner, RingVerifier, SystemRandom};
use herald_peers::keys::method;
use herald_peers::message::{Covered, Message, presented};
use herald_peers::{answer, request};
use herald_testing::FakeClock;
use jiff::Timestamp;
use lunarlight_activitypub::{Delivery, Inbox};
use lunarlight_crypto::{Algorithm, PublicKey, VerifyingKey, encode_base64};
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_signature::cavage::{self, AlgorithmName, Input};
use lunarlight_signature::digest::{CONTENT_DIGEST, Hash};
use lunarlight_signature::message::MOST_FIELD_BYTES;
use serde_json::{Value, json};

const MADE_AT_AB2F7B32: &str =
    include_str!("../fixtures/signatures-made-at-lunarlight-ab2f7b32.test.json");
const RSA: &str = include_str!("../fixtures/rsa-2048-pkcs8.test.hex");

const ED25519_URLS: [(&str, &str); 12] = [
    ("address", "https://peer.example/v1/inbox"),
    ("address", "https://peer.example:8443/v1/inbox"),
    ("address", "https://xn--bcher-kva.example/v1/inbox"),
    ("address", "https://[::1]:8443/v1/inbox"),
    (
        "host",
        "https://herald.example/herald/v1/feeds/releases?after=3",
    ),
    (
        "host",
        "https://herald.example:8443/herald/v1/feeds/releases",
    ),
    ("host", "https://HERALD.Example/herald/v1/feeds/releases"),
    (
        "host",
        "https://herald.example:443/herald/v1/feeds/releases",
    ),
    (
        "host",
        "https://xn--bcher-kva.example/herald/v1/feeds/releases",
    ),
    ("host", "https://[::1]:8443/herald/v1/feeds/releases"),
    ("changed", "https://Bücher.example/herald/v1/feeds/releases"),
    (
        "changed",
        "https://herald.example:0443/herald/v1/feeds/releases",
    ),
];

const RSA_INBOXES: [(&str, &str); 8] = [
    ("address", "https://social.example/inbox"),
    ("address", "https://social.example:8443/users/a/inbox"),
    ("address", "https://social.example/inbox?shared=1"),
    ("address", "https://Social.Example/inbox"),
    ("address", "https://xn--bcher-kva.example/inbox"),
    ("address", "https://[::1]:8443/inbox"),
    ("changed", "https://Bücher.example/inbox"),
    ("changed", "https://social.example:0443/inbox"),
];

const BODY: &str = r#"{"identity":"x"}"#;
const DATE: &str = "Tue, 14 Nov 2023 22:13:20 GMT";
const ACTOR_KEY: &str = "https://herald.example/users/a#main-key";
const ACTIVITY_JSON: &str = "application/activity+json";

fn unhex(text: &str) -> Vec<u8> {
    lunarlight_crypto::decode_hex(text.trim()).unwrap_or_default()
}

fn pem(der: &[u8]) -> String {
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        encode_base64(der)
    )
}

fn ed25519_key() -> Secret<String> {
    Secret::named(
        "PEER",
        pem(&[&lunarlight_crypto::ED25519_PKCS8_PREFIX[..], &[7; 32]].concat()),
    )
}

fn rsa_key() -> Secret<String> {
    Secret::named("ACTOR", pem(&unhex(RSA)))
}

fn sign(algorithm: Algorithm, key: &Secret<String>, message: &[u8]) -> Vec<u8> {
    pollster::block_on(herald_ports::signature(
        &RingSigner::new(SystemRandom),
        algorithm,
        key,
        message,
    ))
    .unwrap_or_default()
}

fn public(algorithm: Algorithm, key: &Secret<String>) -> Vec<u8> {
    pollster::block_on(herald_ports::public_half(
        &RingSigner::new(SystemRandom),
        algorithm,
        key,
    ))
    .unwrap_or_default()
}

fn verify(algorithm: Algorithm, key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    pollster::block_on(herald_ports::verified(
        &RingVerifier::verifying(),
        algorithm,
        key,
        message,
        signature,
    ))
}

fn second(at: i64) -> Timestamp {
    Timestamp::from_second(at).unwrap_or_default()
}

fn ed25519_public() -> [u8; 32] {
    let spki = public(Algorithm::Ed25519, &ed25519_key());
    spki.get(spki.len().saturating_sub(32)..)
        .and_then(|key| key.try_into().ok())
        .unwrap_or_default()
}

fn message<'a>(kind: &str, url: &'a str, fields: &'a [(String, String)]) -> Message<'a> {
    let request = kind == "request";
    Message {
        method: if request { "POST" } else { "GET" },
        url,
        status: (!request).then_some(200),
        fields,
    }
}

/// The message of `kind` to or from `url` as herald signs it by Ed25519.
fn ed25519_signed(kind: &str, form: &str, url: &str) -> Value {
    let key = ed25519_key();
    let request = kind == "request";
    let mut fields = vec![
        ("content-type".to_owned(), "application/json".to_owned()),
        (
            CONTENT_DIGEST.to_owned(),
            Hash::Sha256.field(BODY.as_bytes()),
        ),
    ];
    let covered = Covered {
        components: if request {
            request::demanded().to_vec()
        } else {
            answer::demanded().to_vec()
        },
        created: second(1_700_000_000),
        expires: second(1_700_000_300),
        nonce: request.then(|| "n-1".to_owned()),
        keyid: method("herald.example", &ed25519_public()),
    };
    let base = match covered.base(&message(kind, url, &fields)) {
        Ok(base) => base,
        Err(refused) => {
            return json!({ "kind": kind, "form": form, "url": url, "refused": refused.to_string() });
        }
    };
    let signature = sign(Algorithm::Ed25519, &key, &base);
    fields.extend(covered.fields(&signature).unwrap_or_default());
    json!({
        "kind": kind,
        "form": form,
        "url": url,
        "base": String::from_utf8_lossy(&base),
        "fields": fields,
    })
}

/// A delivery to `inbox` as herald signs it by RSA, its host and target
/// read from the inbox as its delivery reads them.
fn rsa_signed(form: &str, inbox: &str) -> Value {
    let Some(address) = Address::parse(inbox).filter(|address| address.scheme() == "https") else {
        return json!({ "form": form, "inbox": inbox, "refused": true });
    };
    let host = address.authority();
    let target = format!("post {}", address.target());
    let digest = cavage::digest::field(Hash::Sha256, BODY.as_bytes());
    let headers = Headers::received([
        ("Host", host.as_str()),
        ("Date", DATE),
        ("Digest", &digest),
        ("Content-Type", ACTIVITY_JSON),
    ]);
    let request = cavage::Request {
        method: "POST",
        target: inbox,
        headers: &headers,
    };
    let input = Input::new(
        ACTOR_KEY,
        ["(request-target)", "host", "date", "digest", "content-type"],
    )
    .with_algorithm(AlgorithmName::RsaSha256);
    let string = input
        .signing_string(&request)
        .map(|string| String::from_utf8_lossy(string.expose()).into_owned())
        .unwrap_or_default();
    let signature = sign(Algorithm::RsaPkcs1Sha256, &rsa_key(), string.as_bytes());
    json!({
        "form": form,
        "inbox": inbox,
        "host": host,
        "target": target,
        "digest": digest,
        "string": string,
        "signature": input.header(&signature).ok(),
    })
}

/// Every vector this pin makes, in the fixture's shape.
fn made() -> Value {
    let ed25519: Vec<Value> = ["request", "answer"]
        .into_iter()
        .flat_map(|kind| {
            ED25519_URLS
                .iter()
                .map(move |(form, url)| ed25519_signed(kind, form, url))
        })
        .collect();
    let rsa: Vec<Value> = RSA_INBOXES
        .iter()
        .map(|(form, inbox)| rsa_signed(form, inbox))
        .collect();
    json!({ "ed25519": ed25519, "rsa": rsa })
}

fn pinned() -> Value {
    serde_json::from_str(MADE_AT_AB2F7B32).unwrap_or_default()
}

fn text<'a>(vector: &'a Value, member: &str) -> &'a str {
    vector[member].as_str().unwrap_or_default()
}

fn fields(vector: &Value) -> Vec<(String, String)> {
    serde_json::from_value(vector["fields"].clone()).unwrap_or_default()
}

/// Whether this pin checks the Ed25519 `vector` as a receiver given its
/// URL checks it.
fn ed25519_verifies(vector: &Value) -> bool {
    let fields = fields(vector);
    presented(
        &message(text(vector, "kind"), text(vector, "url"), &fields),
        MOST_FIELD_BYTES,
    )
    .is_ok_and(|shown| {
        verify(
            Algorithm::Ed25519,
            &ed25519_public(),
            shown.base(),
            shown.signature(),
        )
    })
}

/// Whether this pin checks the RSA `vector` as herald's inbox does, for a
/// delivery addressed as this pin reads its inbox.
fn rsa_verifies(vector: &Value) -> bool {
    let Some(address) = Address::parse(text(vector, "inbox")) else {
        return false;
    };
    let headers = Headers::received([
        ("Host", text(vector, "host")),
        ("Date", DATE),
        ("Digest", text(vector, "digest")),
        ("Content-Type", ACTIVITY_JSON),
        ("Signature", text(vector, "signature")),
    ]);
    let delivery = Delivery {
        method: "POST",
        path: address.target(),
        headers: &headers,
        body: BODY.as_bytes(),
    };
    let Ok(signed) =
        Inbox::new(&address.authority()).check(delivery, &FakeClock::at(second(1_700_000_000)))
    else {
        return false;
    };
    let request = cavage::Request {
        method: "POST",
        target: address.written(),
        headers: &headers,
    };
    let Some(published) = rsa_published() else {
        return false;
    };
    pollster::block_on(signed.presented().verify(
        &RingVerifier::verifying(),
        Algorithm::RsaPkcs1Sha256,
        VerifyingKey::Public(&published),
        &request,
    )) == Ok(true)
}

/// The actor's public key as an inbox reads it from the PEM the actor
/// publishes.
fn rsa_published() -> Option<PublicKey> {
    PublicKey::from_pem(&public_pem(&public(Algorithm::RsaPkcs1Sha256, &rsa_key()))).ok()
}

fn listed(value: &Value, member: &str) -> Vec<Value> {
    value
        .get(member)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn vectors(algorithm: &str) -> Vec<Value> {
    listed(&pinned(), algorithm)
}

#[test]
fn the_fixture_names_where_it_was_made_and_holds_every_url_form() {
    let pinned = pinned();
    assert_eq!(
        pinned["made_by"],
        json!("herald 1a497de97 at Lunarlight ab2f7b32bcd1eb7b36016eb33926f81475397b38")
    );
    assert_eq!(vectors("ed25519").len(), ED25519_URLS.len() * 2);
    assert_eq!(vectors("rsa").len(), RSA_INBOXES.len());
}

#[test]
fn every_signature_herald_made_at_lunarlight_ab2f7b32_verifies_here() {
    for vector in vectors("ed25519") {
        if text(&vector, "form") != "changed" {
            assert!(ed25519_verifies(&vector), "{vector}");
        }
    }
    for vector in vectors("rsa") {
        if text(&vector, "form") != "changed" {
            assert!(rsa_verifies(&vector), "{vector}");
        }
    }
}

#[test]
fn herald_signs_every_url_it_writes_byte_for_byte_as_at_lunarlight_ab2f7b32() {
    let made = made();
    for algorithm in ["ed25519", "rsa"] {
        let here = listed(&made, algorithm);
        for (before, now) in vectors(algorithm).iter().zip(&here) {
            if text(before, "form") != "changed" {
                assert_eq!(now, before);
            }
        }
    }
}

#[test]
fn the_two_url_forms_lunarlight_reads_otherwise_since_ab2f7b32_are_signed_as_written_here() {
    let made = made();
    let here = listed(&made, "ed25519");
    let changed: Vec<(Value, Value)> = vectors("ed25519")
        .into_iter()
        .zip(here)
        .filter(|(before, _)| text(before, "form") == "changed")
        .collect();
    assert_eq!(changed.len(), 4);
    for (before, now) in &changed {
        let (then, target) = if text(before, "url").contains("Bücher") {
            (
                "https://bücher.example/herald/v1/feeds/releases",
                "https://xn--bcher-kva.example/herald/v1/feeds/releases",
            )
        } else {
            (
                "https://herald.example:0443/herald/v1/feeds/releases",
                "https://herald.example/herald/v1/feeds/releases",
            )
        };
        assert!(
            text(before, "base").contains(&format!(": {then}\n")),
            "{before}"
        );
        assert!(
            text(now, "base").contains(&format!(": {target}\n")),
            "{now}"
        );
        assert!(!ed25519_verifies(before), "{before}");
        assert!(ed25519_verifies(now), "{now}");
    }
    let here = listed(&made, "rsa");
    for (before, now) in vectors("rsa").iter().zip(&here) {
        if text(before, "form") == "changed" {
            assert_eq!(now, before);
            assert!(rsa_verifies(before), "{before}");
        }
    }
}
