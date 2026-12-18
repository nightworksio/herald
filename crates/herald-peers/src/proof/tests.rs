use lunarlight_crypto::Hash;
use lunarlight_json::{Integers, Kind, canonical};
use lunarlight_signature::multibase;
use lunarlight_signature::proof::{PROOF, SIGNATURE_LENGTH, Shape};
use serde_json::{Map, json};

use super::*;

const KEY_ID: &str = "https://herald.example/.well-known/herald#z6Mkkey";

const SIGNATURE: [u8; SIGNATURE_LENGTH] = [7; SIGNATURE_LENGTH];

fn at() -> Timestamp {
    "2023-02-24T23:36:38.250Z".parse().unwrap_or_default()
}

fn event() -> Value {
    json!({
        "@context": ["https://www.w3.org/ns/credentials/v2", "https://herald.example/ns"],
        "identity": "github.com/nightworksio/herald/v1.0.0",
        "version": "1.0.0",
    })
}

fn options() -> Value {
    json!({
        "@context": ["https://www.w3.org/ns/credentials/v2", "https://herald.example/ns"],
        "type": "DataIntegrityProof",
        "cryptosuite": "eddsa-jcs-2022",
        "created": "2023-02-24T23:36:38Z",
        "verificationMethod": KEY_ID,
        "proofPurpose": "assertionMethod",
    })
}

#[test]
fn the_message_is_the_hash_of_the_proof_options_with_the_object_s_context_then_of_the_object() {
    let ready = unproved(&event(), KEY_ID, at());
    let expected = [
        Hash::Sha256.digest(
            canonical(&options(), Integers::Exact)
                .unwrap_or_default()
                .as_bytes(),
        ),
        Hash::Sha256.digest(
            canonical(&event(), Integers::Exact)
                .unwrap_or_default()
                .as_bytes(),
        ),
    ]
    .concat();
    assert_eq!(ready.map(|ready| ready.message().to_vec()), Ok(expected));
}

#[test]
fn a_proved_object_carries_its_assertion_made_at_its_second_and_its_signature_in_base58btc() {
    let ready = unproved(&event(), KEY_ID, at()).unwrap();
    let mut expected = event();
    let mut proof = options();
    if let Some(fields) = proof.as_object_mut() {
        fields.insert(
            "proofValue".to_owned(),
            json!(multibase::encode(&SIGNATURE)),
        );
    }
    if let Some(members) = expected.as_object_mut() {
        members.insert(PROOF.to_owned(), proof);
    }
    assert_eq!(proved(&ready, &SIGNATURE).ok(), Some(expected));
}

#[test]
fn a_shown_proof_names_its_key_and_the_same_message_it_was_made_over() {
    for document in [event(), json!({ "identity": "x", "n": 1.5 })] {
        let ready = unproved(&document, KEY_ID, at()).unwrap();
        let shown = shown(&proved(&ready, &SIGNATURE).unwrap()).unwrap();
        assert_eq!(shown.method(), KEY_ID);
        assert_eq!(shown.created(), Some("2023-02-24T23:36:38Z"));
        assert_eq!(shown.signature(), SIGNATURE);
        assert_eq!(shown.message(), ready.message());
    }
}

#[test]
fn proving_again_replaces_the_proof_the_object_carried() {
    let first = unproved(&event(), KEY_ID, at()).unwrap();
    let proved = proved(&first, &SIGNATURE).unwrap();
    assert_eq!(
        unproved(&proved, KEY_ID, at()).map(|again| again.message().to_vec()),
        Ok(first.message().to_vec())
    );
}

fn good_proof() -> Map<String, Value> {
    json!({
        "type": "DataIntegrityProof",
        "cryptosuite": "eddsa-jcs-2022",
        "created": "2023-02-24T23:36:38Z",
        "verificationMethod": KEY_ID,
        "proofPurpose": "assertionMethod",
        "proofValue": multibase::encode(&SIGNATURE),
    })
    .as_object()
    .cloned()
    .unwrap_or_default()
}

#[test]
fn a_proof_that_asserts_nothing_says_not_when_it_was_made_or_is_of_another_shape_is_refused() {
    let changed = |name: &str, value: Option<Value>| {
        let mut proof = good_proof();
        match value {
            Some(value) => proof.insert(name.to_owned(), value),
            None => proof.remove(name),
        };
        json!({ "identity": "x", "proof": proof })
    };
    for (document, refused) in [
        (json!([1]), Unproven::NotAnObject),
        (json!({ "identity": "x" }), Unproven::Unproved),
        (
            changed("proofPurpose", Some(json!("authentication"))),
            Unproven::Purpose,
        ),
        (changed("created", None), Unproven::Undated),
        (
            changed("created", Some(json!(1))),
            Unproven::Shape(Shape::Time),
        ),
        (changed("type", None), Unproven::Shape(Shape::Type)),
        (
            json!({ "n": 9_007_199_254_740_993_u64, "proof": good_proof() }),
            Unproven::Uncanonical(Kind::Inexact),
        ),
    ] {
        assert_eq!(shown(&document).err(), Some(refused));
    }
}

#[test]
fn an_object_that_cannot_be_proved_says_why() {
    assert_eq!(
        unproved(&json!("text"), KEY_ID, at()).err(),
        Some(Unproven::NotAnObject)
    );
    assert_eq!(
        unproved(&json!({ "n": u64::MAX }), KEY_ID, at()).err(),
        Some(Unproven::Uncanonical(Kind::Inexact))
    );
}
