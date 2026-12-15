//! herald's keys as its config holds them, handed to Lunarlight's crypto
//! ports: a shared secret is its text, a private key its PEM, and a key a
//! signature is checked with the bytes herald keeps of it.

use lunarlight_crypto::{
    Algorithm, CryptoError, KeyKind, PrivateKey, PublicKey, Sealer, Sealing, SharedKey, Signer,
    SigningKey, Verifier, VerifyingKey,
};
use lunarlight_secret::Secret;

/// The signature of `message` by the key `key` holds under `algorithm`: an
/// HMAC's shared secret as its text, and any other key as the PEM of its
/// PKCS#8, or of an RSA key's PKCS#1.
///
/// # Errors
///
/// [`CryptoError::WrongKey`] where `key` holds no key of the kind
/// `algorithm` takes, and whatever `signer` refuses.
pub async fn signature<G: Signer + ?Sized>(
    signer: &G,
    algorithm: Algorithm,
    key: &Secret<String>,
    message: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    if algorithm.key() == KeyKind::Shared {
        let shared = SharedKey::from_text(key).map_err(|_| unfit(algorithm, key))?;
        return signer
            .sign(algorithm, SigningKey::Shared(&shared), message)
            .await;
    }
    let private = private(algorithm, key)?;
    signer
        .sign(algorithm, SigningKey::Private(&private), message)
        .await
}

/// The public half of the private key `key` holds as PEM, under
/// `algorithm`, as a DER `SubjectPublicKeyInfo`: what an ActivityPub actor
/// publishes as its `publicKeyPem`.
///
/// # Errors
///
/// [`CryptoError::WrongKey`] where `key` holds no private key of the kind
/// `algorithm` takes, and whatever `signer` refuses.
pub async fn public_half<G: Signer + ?Sized>(
    signer: &G,
    algorithm: Algorithm,
    key: &Secret<String>,
) -> Result<Vec<u8>, CryptoError> {
    let private = private(algorithm, key)?;
    SigningKey::Private(&private).fitting(algorithm)?;
    Ok(signer.public(&private).await?.to_spki())
}

/// `plain` sealed under the shared secret `key` holds as text, as `sealing`
/// says.
///
/// # Errors
///
/// [`CryptoError::Unsealable`] where `key` is empty, or nothing can be
/// sealed on this host.
pub async fn sealed_with<S: Sealer + ?Sized>(
    host: &S,
    key: &Secret<String>,
    sealing: Sealing<'_>,
    plain: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let shared = SharedKey::from_text(key).map_err(|_| CryptoError::Unsealable {
        name: key.name().map(str::to_owned),
    })?;
    host.seal(&shared, sealing, plain).await
}

/// What [`sealed_with`] sealed under `key` as `sealing` says, opened.
///
/// # Errors
///
/// [`CryptoError::Unsealed`] where `key` is empty, or `sealed` was sealed
/// under another key, purpose or bound data, or changed since.
pub async fn opened_with<S: Sealer + ?Sized>(
    host: &S,
    key: &Secret<String>,
    sealing: Sealing<'_>,
    sealed: &[u8],
) -> Result<Secret<Vec<u8>>, CryptoError> {
    let shared = SharedKey::from_text(key).map_err(|_| CryptoError::Unsealed {
        name: key.name().map(str::to_owned),
    })?;
    host.open(&shared, sealing, sealed).await
}

/// Whether `signature` is the signature of `message` under `algorithm` by
/// the key herald keeps as `key`: an HMAC's shared secret, an Ed25519 key's
/// 32 bytes, or an RSA key's PKCS#1 `RSAPublicKey`. A key that is none of
/// these, and one `verifier` refuses, holds no signature.
pub async fn verified<V: Verifier + ?Sized>(
    verifier: &V,
    algorithm: Algorithm,
    key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> bool {
    let checked = if algorithm.key() == KeyKind::Shared {
        let Ok(shared) = SharedKey::new(Secret::new(key.to_vec())) else {
            return false;
        };
        verifier
            .verify(algorithm, VerifyingKey::Shared(&shared), message, signature)
            .await
    } else {
        let Some(public) = public(algorithm.key(), key) else {
            return false;
        };
        verifier
            .verify(algorithm, VerifyingKey::Public(&public), message, signature)
            .await
    };
    checked == Ok(true)
}

/// The public key of `kind` herald keeps as `key`.
fn public(kind: KeyKind, key: &[u8]) -> Option<PublicKey> {
    match kind {
        KeyKind::Ed25519 => PublicKey::ed25519(key).ok(),
        KeyKind::Rsa => PublicKey::from_pkcs1(key).ok(),
        _ => None,
    }
}

/// The private key `key` holds as PEM, for `algorithm`.
fn private(algorithm: Algorithm, key: &Secret<String>) -> Result<PrivateKey, CryptoError> {
    PrivateKey::from_pem(key).map_err(|_| unfit(algorithm, key))
}

/// `key` is no key `algorithm` takes.
fn unfit(algorithm: Algorithm, key: &Secret<String>) -> CryptoError {
    CryptoError::WrongKey {
        algorithm,
        name: key.name().map(str::to_owned),
    }
}

#[cfg(test)]
pub(crate) mod tests;
