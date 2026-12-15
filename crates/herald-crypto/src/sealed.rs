//! A value sealed in a libsodium sealed box (`crypto_box_seal`) under a
//! Curve25519 public key, as GitHub takes an Actions secret's value
//! (ADR-0097): an ephemeral key pair made for the one value, its public
//! half sent before the box, and nothing that opens it kept.

use std::fmt;

use crypto_box::PublicKey;
use crypto_box::aead::OsRng;
use lunarlight_secret::Secret;

/// The bytes of a Curve25519 public key.
pub const PUBLIC_KEY_LENGTH: usize = crypto_box::KEY_SIZE;

/// Why nothing was sealed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsealed {
    /// The public key is not 32 bytes long; it is this many.
    KeyLength(usize),
    /// The box could not be made.
    Sealing,
}

impl fmt::Display for Unsealed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeyLength(length) => write!(
                f,
                "the public key is {length} bytes long, not the {PUBLIC_KEY_LENGTH} of a Curve25519 key"
            ),
            Self::Sealing => f.write_str("the sealed box could not be made"),
        }
    }
}

/// `value` sealed under `public`, a Curve25519 public key, as libsodium's
/// `crypto_box_seal` seals it.
///
/// # Errors
///
/// Where `public` is not a Curve25519 public key's 32 bytes.
pub fn sealed_box(public: &[u8], value: &Secret<String>) -> Result<Vec<u8>, Unsealed> {
    let key: [u8; PUBLIC_KEY_LENGTH] = public
        .try_into()
        .map_err(|_| Unsealed::KeyLength(public.len()))?;
    let sealed = PublicKey::from(key).seal(&mut OsRng, value.expose().as_bytes());
    sealed.map_err(|_| Unsealed::Sealing)
}

#[cfg(test)]
mod tests;
