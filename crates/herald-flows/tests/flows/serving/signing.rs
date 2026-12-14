//! The world's signer, and what it fails at.

use herald_ports::{Algorithm, CryptoError, Sealing, Signer};
use herald_testing::{FakeSigner, fake_ed25519};
use lunarlight_secret::Secret;

/// The world's signer: the fake one, but where the world signs `sized`,
/// an Ed25519 key of 32 bytes signs as long as a real key's signature is,
/// as a peer reading a proof demands.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Signing(pub(crate) bool, pub(crate) Broken);

/// What the world's signer fails at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Broken {
    Nothing,
    Random,
    Seal,
    Sign,
}

impl Signer for Signing {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: &Secret<String>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if self.1 == Broken::Sign {
            return Err(CryptoError::BadKey {
                name: key.name().unwrap_or_default().to_owned(),
            });
        }
        let value = key.expose().as_bytes();
        if self.0 && algorithm == Algorithm::Ed25519 && value.len() == 32 {
            return Ok(fake_ed25519(value, message));
        }
        FakeSigner.sign(algorithm, key, message).await
    }

    async fn seal(
        &self,
        key: &Secret<String>,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if self.1 == Broken::Seal {
            return Err(CryptoError::Unsealable {
                name: key.name().unwrap_or_default().to_owned(),
            });
        }
        FakeSigner.seal(key, sealing, plain).await
    }

    async fn open(
        &self,
        key: &Secret<String>,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        FakeSigner.open(key, sealing, sealed).await
    }

    async fn public(
        &self,
        algorithm: Algorithm,
        key: &Secret<String>,
    ) -> Result<Vec<u8>, CryptoError> {
        FakeSigner.public(algorithm, key).await
    }

    async fn random(&self, length: usize) -> Option<Vec<u8>> {
        FakeSigner
            .random(length)
            .await
            .filter(|_| self.1 != Broken::Random)
    }
}
