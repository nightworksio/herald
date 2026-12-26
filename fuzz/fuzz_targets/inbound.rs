//! Whatever headers and body an ActivityPub activity carries, and wherever
//! it was sent, reading its claim answers a claim or a refusal: a claim
//! names its signer and carries a signature that is not empty. No text an
//! actor publishes as its key stops the reading of it.

#![no_main]

use herald_core::{Addressed, Inbound, activity_claim, actor_public_key};
use jiff::Timestamp;
use libfuzzer_sys::fuzz_target;

const HEADERS: [&str; 4] = ["Host", "Date", "Digest", "Signature"];

fuzz_target!(|input: (Vec<String>, Vec<u8>, i64, String, String)| {
    let (values, body, now, target, audience) = input;
    let Ok(now) = Timestamp::from_second(now) else {
        return;
    };
    let headers: Vec<(&str, &str)> = HEADERS
        .iter()
        .zip(values.iter())
        .map(|(header, value)| (*header, value.as_str()))
        .collect();
    let to = Addressed {
        target: &target,
        audience: &audience,
    };
    if let Ok(claim) = activity_claim(to, &headers, &body, now, &Inbound::DEFAULT) {
        assert!(!claim.signer.is_empty());
        assert!(!claim.signature.is_empty());
    }
    let _ = actor_public_key(&format!(
        "-----BEGIN PUBLIC KEY-----{}-----END PUBLIC KEY-----",
        String::from_utf8_lossy(&body)
    ));
});
