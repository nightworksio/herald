//! A JSON value written one way only, as RFC 8785 (the JSON
//! Canonicalization Scheme) writes it, so two instances hash and sign the
//! same bytes: Lunarlight's canonical form of the value as `serde_json`
//! writes it.

use lunarlight_json::{Integers, Kind, Limits, Options, parse};
use serde_json::Value;

/// How a value herald already holds is read back: whole, however long or
/// deep, as it was bounded where it was read in.
pub(crate) const HELD: Limits = Limits::new().bytes(usize::MAX).depth(usize::MAX);

/// `value` written canonically, an integer no double holds refused.
///
/// # Errors
///
/// [`Kind::Inexact`] for an integer that reads as a double written
/// otherwise, which has no canonical form.
pub fn canonical(value: &Value) -> Result<String, Kind> {
    parse(&value.to_string(), &Options::new().limits(HELD))
        .and_then(|document| document.canonical(Integers::Exact))
        .map_err(|error| error.reason())
}

#[cfg(test)]
mod tests;
