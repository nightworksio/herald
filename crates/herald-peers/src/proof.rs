//! Integrity proofs on herald's objects: Lunarlight's W3C Data Integrity
//! proofs by the `eddsa-jcs-2022` cryptosuite, made by the origin's
//! Ed25519 key to assert the object, said when they were made, and kept
//! unchanged by whoever passes the object on.

use jiff::Timestamp;
use lunarlight_json::Limits;
use lunarlight_signature::proof::{self, Options, PROOF, Shown, Unproved, Unproven};
use serde_json::Value;

/// How a value herald already holds is read back: whole, however long or
/// deep, as it was bounded where it was read in.
const HELD: Limits = Limits::new().bytes(usize::MAX).depth(usize::MAX);

/// What herald's proofs assert.
pub const PURPOSE: &str = "assertionMethod";

/// `document`, without any proof it carries, ready to be proved by the
/// key `method` names, as made at `created`.
///
/// # Errors
///
/// The document is not an object, or has no canonical form.
pub fn unproved(document: &Value, method: &str, created: Timestamp) -> Result<Unproved, Unproven> {
    let options = Options {
        created: Some(created),
        ..Options::new(method, PURPOSE)
    };
    proof::unproved(&document.to_string(), &options, HELD)
}

/// `document`, made ready as `ready`, carrying the proof `signature`
/// completes in place of any it carried.
#[must_use]
pub fn proved(mut document: Value, ready: &Unproved, signature: &[u8]) -> Value {
    if let Some(members) = document.as_object_mut() {
        members.insert(PROOF.to_owned(), ready.proof(signature).to_serde());
    }
    document
}

/// The proof `document` carries, with the bytes its signature must be of:
/// one that asserts it and says when it was made.
///
/// # Errors
///
/// The document is not an object, carries no proof, its proof is not one
/// object of the cryptosuite, asserts nothing or says not when it was
/// made, its contexts disagree, or it has no canonical form.
pub fn shown(document: &Value) -> Result<Shown, Unproven> {
    let shown = proof::shown(&document.to_string(), HELD)?;
    if shown.purpose() != PURPOSE {
        return Err(Unproven::Purpose);
    }
    if shown.created().is_none() {
        return Err(Unproven::Undated);
    }
    Ok(shown)
}

#[cfg(test)]
mod tests;
