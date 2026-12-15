use std::future::Future;

use lunarlight_crypto::{
    Algorithm, CryptoError, PrivateKey, PublicKey, Sealer, Sealing, SharedKey, Signer, SigningKey,
    Verifier, VerifyingKey,
};
use lunarlight_crypto_webcrypto::WebCrypto;
use lunarlight_rand::{Random, RandomError, SystemRandom};
use lunarlight_secret::Secret;

/// Signs, verifies and seals with Lunarlight's backend over the host's Web
/// Crypto, and draws random bytes from the host's
/// `crypto.getRandomValues`, which that backend draws its nonces from too.
#[derive(Debug, Clone)]
pub(crate) struct WorkerCrypto(WebCrypto<SystemRandom>);

impl Default for WorkerCrypto {
    fn default() -> Self {
        Self(WebCrypto::new(SystemRandom))
    }
}

impl Signer for WorkerCrypto {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        self.0.sign(algorithm, key, message)
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        self.0.public(key)
    }
}

impl Sealer for WorkerCrypto {
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        self.0.seal(key, sealing, plain)
    }

    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        self.0.open(key, sealing, sealed)
    }
}

impl Verifier for WorkerCrypto {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        self.0.verify(algorithm, key, message, signature)
    }
}

impl Random for WorkerCrypto {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        self.0.random().fill(bytes)
    }
}
