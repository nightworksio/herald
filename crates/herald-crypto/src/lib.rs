//! Lunarlight's signing, verifying and sealing ports on ring (ADR-0007),
//! for each driver that compiles it: the native binary, the WASI component
//! and Fastly Compute; and, where the `keygen` feature is on, as the native
//! CLI builds it, new RSA keys on AWS-LC; and, where the `sealed-box`
//! feature is on, a value sealed in a libsodium sealed box.

#[cfg(feature = "keygen")]
pub mod keygen;
#[cfg(feature = "sealed-box")]
pub mod sealed;

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_crypto::{
    Algorithm, Cipher, CryptoError, KeyKind, Material, PrivateKey, PublicKey, Sealer, Sealing,
    SharedKey, Signer, SigningKey, Verifier, VerifyingKey,
};
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::Secret;
use ring::aead::{AES_256_GCM, Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};
use ring::hmac;
use ring::rand::{SecureRandom as _, SystemRandom};
use ring::signature::{
    ED25519, Ed25519KeyPair, KeyPair as _, RSA_PKCS1_2048_8192_SHA256, RSA_PKCS1_SHA256,
    RsaKeyPair, UnparsedPublicKey,
};

/// Signs with ring: HMAC-SHA256 under a shared key, and Ed25519 or RSA over
/// SHA-256 under a private key. Each RSA key pair it parses is kept by the
/// name the config gives its secret, until the last clone of the signer is
/// dropped. It seals with AES-256-GCM or ChaCha20-Poly1305, and draws random
/// bytes from ring's `SystemRandom`.
#[derive(Debug, Clone, Default)]
pub struct RingSigner {
    pairs: Arc<Mutex<BTreeMap<String, Arc<RsaKeyPair>>>>,
}

/// Verifies with ring: HMAC-SHA256 under a shared key, and Ed25519 or RSA
/// over SHA-256 under a public key.
#[derive(Debug, Clone, Copy, Default)]
pub struct RingVerifier;

/// The refusal of the key named `name`.
fn refused(name: Option<&str>) -> CryptoError {
    CryptoError::Refused {
        name: name.map(str::to_owned),
    }
}

impl RingSigner {
    fn rsa_pair(&self, key: &PrivateKey) -> Option<Arc<RsaKeyPair>> {
        let name = key.name().unwrap_or_default();
        let mut pairs = self.pairs.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pair) = pairs.get(name) {
            return Some(Arc::clone(pair));
        }
        let pair = Arc::new(RsaKeyPair::from_pkcs8(key.pkcs8_der().expose()).ok()?);
        pairs.insert(name.to_owned(), Arc::clone(&pair));
        Some(pair)
    }

    fn signed(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let unread = || refused(key.name());
        match (algorithm, key.fitting(algorithm)?) {
            (Algorithm::HmacSha256, SigningKey::Shared(shared)) => {
                let key = hmac::Key::new(hmac::HMAC_SHA256, shared.secret().expose());
                Ok(hmac::sign(&key, message).as_ref().to_vec())
            }
            (Algorithm::Ed25519, SigningKey::Private(private)) => {
                Ed25519KeyPair::from_pkcs8_maybe_unchecked(private.pkcs8_der().expose())
                    .ok()
                    .map(|pair| pair.sign(message).as_ref().to_vec())
                    .ok_or_else(unread)
            }
            (Algorithm::RsaPkcs1Sha256, SigningKey::Private(private)) => self
                .rsa_pair(private)
                .and_then(|pair| {
                    let mut signature = vec![0; pair.public().modulus_len()];
                    pair.sign(
                        &RSA_PKCS1_SHA256,
                        &SystemRandom::new(),
                        message,
                        &mut signature,
                    )
                    .ok()
                    .map(|()| signature)
                })
                .ok_or_else(unread),
            _ => Err(CryptoError::Unsupported { algorithm }),
        }
    }

    /// The public half of `key`: an Ed25519 or an RSA key.
    ///
    /// # Errors
    ///
    /// [`CryptoError::UnsupportedKey`] where `key` is of another kind, and
    /// [`CryptoError::Refused`] where ring reads no key pair of it.
    pub fn public_key(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        let der = key.pkcs8_der().expose();
        let public = match key.kind() {
            KeyKind::Ed25519 => Ed25519KeyPair::from_pkcs8_maybe_unchecked(der)
                .ok()
                .and_then(|pair| PublicKey::ed25519(pair.public_key().as_ref()).ok()),
            KeyKind::Rsa => self
                .rsa_pair(key)
                .and_then(|pair| PublicKey::from_pkcs1(pair.public().as_ref()).ok()),
            kind => {
                return Err(CryptoError::UnsupportedKey {
                    kind,
                    name: key.name().map(str::to_owned),
                });
            }
        };
        public.ok_or_else(|| refused(key.name()))
    }
}

/// The key HKDF-SHA256 derives from `key` for `sealing`, for its cipher.
fn sealing_key(key: &SharedKey, sealing: Sealing<'_>) -> Option<LessSafeKey> {
    let cipher = match sealing.cipher {
        Cipher::Aes256Gcm => &AES_256_GCM,
        Cipher::ChaCha20Poly1305 => &CHACHA20_POLY1305,
    };
    let extracted = Salt::new(HKDF_SHA256, &[]).extract(key.secret().expose());
    let info = sealing.info();
    let derived = extracted.expand(&info, cipher).ok()?;
    Some(LessSafeKey::new(UnboundKey::from(derived)))
}

/// `plain` sealed under `key` as `with` says, a fresh nonce first.
fn sealed(key: &SharedKey, with: Sealing<'_>, plain: &[u8]) -> Option<Vec<u8>> {
    let sealing = sealing_key(key, with)?;
    let mut nonce = [0; NONCE_LEN];
    SystemRandom::new().fill(&mut nonce).ok()?;
    let mut held = plain.to_vec();
    sealing
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(with.bound),
            &mut held,
        )
        .ok()?;
    Some([&nonce[..], &held].concat())
}

/// What `sealed` holds, sealed under `key` as `with` says.
fn opened(key: &SharedKey, with: Sealing<'_>, sealed: &[u8]) -> Option<Secret<Vec<u8>>> {
    let sealing = sealing_key(key, with)?;
    let (nonce, held) = sealed.split_at_checked(NONCE_LEN)?;
    let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
    let mut held = held.to_vec();
    let length = sealing
        .open_in_place(nonce, Aad::from(with.bound), &mut held)
        .ok()?
        .len();
    held.truncate(length);
    Some(Secret::new(held))
}

impl Signer for RingSigner {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(self.signed(algorithm, key, message))
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(self.public_key(key))
    }
}

impl Sealer for RingSigner {
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        let unsealable = CryptoError::Unsealable {
            name: key.name().map(str::to_owned),
        };
        ready(sealed(key, sealing, plain).ok_or(unsealable))
    }

    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(
            opened(key, sealing, sealed).ok_or_else(|| CryptoError::Unsealed {
                name: key.name().map(str::to_owned),
            }),
        )
    }
}

impl Random for RingSigner {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        SystemRandom::new().fill(bytes).map_err(unavailable)
    }
}

fn unavailable(_: ring::error::Unspecified) -> RandomError {
    RandomError::Unavailable {
        detail: "ring's SystemRandom gave no bytes".to_owned(),
    }
}

impl RingVerifier {
    fn checked(
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        match (algorithm, key.fitting(algorithm)?) {
            (Algorithm::HmacSha256, VerifyingKey::Shared(shared)) => {
                let key = hmac::Key::new(hmac::HMAC_SHA256, shared.secret().expose());
                Ok(hmac::verify(&key, message, signature).is_ok())
            }
            (Algorithm::Ed25519, VerifyingKey::Public(public)) => Ok(matches!(
                public.material(),
                Material::Ed25519(raw)
                    if UnparsedPublicKey::new(&ED25519, raw).verify(message, signature).is_ok()
            )),
            (Algorithm::RsaPkcs1Sha256, VerifyingKey::Public(public)) => {
                Ok(public.to_pkcs1().is_some_and(|der| {
                    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, der)
                        .verify(message, signature)
                        .is_ok()
                }))
            }
            _ => Err(CryptoError::Unsupported { algorithm }),
        }
    }
}

impl Verifier for RingVerifier {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Self::checked(algorithm, key, message, signature))
    }
}

#[cfg(test)]
mod tests;
