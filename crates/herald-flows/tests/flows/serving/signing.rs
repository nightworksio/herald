//! The world's signer, and what it fails at.

use herald_testing::{FakeSigner, fake_ed25519};
use lunarlight_crypto::{
    Algorithm, CryptoError, Material, PrivateKey, PublicKey, Sealer, Sealing, SharedKey, Signer,
    SigningKey,
};
use lunarlight_rand::{Random, RandomError, Undrawn};
use lunarlight_secret::Secret;

/// The world's signer: the fake one, but where the world signs `sized`,
/// an Ed25519 key signs as long as a real key's signature is, as a peer
/// reading a proof demands.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Signing(pub(crate) bool, pub(crate) Broken);

/// What the world's signer fails at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Broken {
    Key,
    Nothing,
    Public,
    Random,
    Seal,
    Sign,
}

impl Signing {
    /// The refusal of the key `name` where the world's signer fails at one
    /// of `broken`.
    fn refusing(self, name: Option<&str>, broken: &[Broken]) -> Result<(), CryptoError> {
        if broken.contains(&self.1) {
            return Err(CryptoError::Refused {
                name: name.map(str::to_owned),
            });
        }
        Ok(())
    }
}

impl Signer for Signing {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.refusing(key.name(), &[Broken::Key, Broken::Sign])?;
        if let (true, Algorithm::Ed25519, SigningKey::Private(private)) = (self.0, algorithm, key)
            && let Material::Ed25519(raw) = FakeSigner.public(private).await?.material()
        {
            return Ok(fake_ed25519(raw, message));
        }
        FakeSigner.sign(algorithm, key, message).await
    }

    async fn public(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        self.refusing(key.name(), &[Broken::Key])?;
        if self.1 == Broken::Public {
            let rsa = PrivateKey::from_pem(&herald_testing::rsa_key("RSA", 1)).unwrap();
            return FakeSigner.public(&rsa).await;
        }
        FakeSigner.public(key).await
    }
}

impl Sealer for Signing {
    async fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if self.1 == Broken::Seal {
            return Err(CryptoError::Unsealable {
                name: key.name().map(str::to_owned),
            });
        }
        FakeSigner.seal(key, sealing, plain).await
    }

    async fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        FakeSigner.open(key, sealing, sealed).await
    }
}

impl Random for Signing {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        if self.1 == Broken::Random {
            return Undrawn.fill(bytes);
        }
        FakeSigner.fill(bytes)
    }
}
