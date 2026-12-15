//! Bridges between herald's ports and values and Lunarlight's (ADR-0143):
//! each keeps all a value holds, and refuses a value the other side cannot
//! hold. Every herald crate that hands a value to Lunarlight or takes one
//! from it converts it here.

use std::fmt;

use herald_ports::{Algorithm, Sealing};

/// Why a value has no counterpart on the other side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unbridged {
    /// A signature algorithm herald neither signs nor checks under.
    Algorithm,
    /// A cipher herald seals nothing with.
    Cipher,
}

impl fmt::Display for Unbridged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Algorithm => f.write_str("herald neither signs nor checks under the algorithm"),
            Self::Cipher => f.write_str("herald seals nothing with the cipher"),
        }
    }
}

impl std::error::Error for Unbridged {}

/// `algorithm` as Lunarlight names it.
#[must_use]
pub const fn algorithm_to_lunarlight(algorithm: Algorithm) -> lunarlight_crypto::Algorithm {
    match algorithm {
        Algorithm::HmacSha256 => lunarlight_crypto::Algorithm::HmacSha256,
        Algorithm::Ed25519 => lunarlight_crypto::Algorithm::Ed25519,
        Algorithm::RsaSha256 => lunarlight_crypto::Algorithm::RsaPkcs1Sha256,
    }
}

/// `algorithm` as herald names it.
///
/// # Errors
///
/// [`Unbridged::Algorithm`] where herald neither signs nor checks under it.
pub const fn algorithm_to_herald(
    algorithm: lunarlight_crypto::Algorithm,
) -> Result<Algorithm, Unbridged> {
    match algorithm {
        lunarlight_crypto::Algorithm::HmacSha256 => Ok(Algorithm::HmacSha256),
        lunarlight_crypto::Algorithm::Ed25519 => Ok(Algorithm::Ed25519),
        lunarlight_crypto::Algorithm::RsaPkcs1Sha256 => Ok(Algorithm::RsaSha256),
        _ => Err(Unbridged::Algorithm),
    }
}

/// `sealing` as Lunarlight holds it, sealed with AES-256-GCM, as herald
/// seals every value.
#[must_use]
pub const fn sealing_to_lunarlight(sealing: Sealing<'_>) -> lunarlight_crypto::Sealing<'_> {
    let Sealing { purpose, bound } = sealing;
    lunarlight_crypto::Sealing::new(purpose, bound)
}

/// `sealing` as herald holds it.
///
/// # Errors
///
/// [`Unbridged::Cipher`] where it is sealed with a cipher other than
/// AES-256-GCM.
pub const fn sealing_to_herald(
    sealing: lunarlight_crypto::Sealing<'_>,
) -> Result<Sealing<'_>, Unbridged> {
    let lunarlight_crypto::Sealing {
        purpose,
        bound,
        cipher,
    } = sealing;
    match cipher {
        lunarlight_crypto::Cipher::Aes256Gcm => Ok(Sealing { purpose, bound }),
        lunarlight_crypto::Cipher::ChaCha20Poly1305 => Err(Unbridged::Cipher),
    }
}

#[cfg(test)]
mod tests;
