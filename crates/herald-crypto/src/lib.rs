//! The signing, verifying and sealing ports of each driver that compiles
//! ring: the native binary, the WASI component and Fastly Compute (ADR-0007),
//! carried out by Lunarlight's [`Ring`]; and, where the `keygen` feature is
//! on, as the native CLI builds it, new RSA keys on AWS-LC.

#[cfg(feature = "keygen")]
pub mod keygen;

pub use lunarlight_crypto_native::Ring;
pub use lunarlight_rand::SystemRandom;

/// What signs, seals and draws random bytes: Lunarlight's [`Ring`], each
/// nonce and random byte drawn from the system's generator. Made with
/// `RingSigner::new(SystemRandom)`.
pub type RingSigner = Ring<SystemRandom>;

/// What verifies: Lunarlight's [`Ring`], drawing nothing. Made with
/// `RingVerifier::verifying()`.
pub type RingVerifier = Ring<()>;
