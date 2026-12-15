//! herald's keys as its config holds them, handed to Lunarlight's crypto
//! ports: a shared secret is its text, a private key its PEM, and a key a
//! signature is checked with the bytes herald keeps of it.

use lunarlight_crypto::{
    Algorithm, CryptoError, Key, KeyKind, PublicKey, Sealer, Sealing, SharedKey, Signer, Verifier,
    VerifyingKey,
};
use lunarlight_secret::Secret;

/// The signature of `message` by the key `key` holds under `algorithm`: an
/// HMAC's shared secret as its text, and any other key as the PEM of its
/// PKCS#8, or of an RSA key's PKCS#1.
///
/// # Errors
///
/// [`CryptoError::Unread`] where `key` cannot be read as the key
/// `algorithm` takes, [`CryptoError::WrongKey`] where it holds a key of
/// another kind, and whatever `signer` refuses.
pub async fn signature<G: Signer + ?Sized>(
    signer: &G,
    algorithm: Algorithm,
    key: &Secret<String>,
    message: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let key = Key::read(algorithm, key)?;
    signer.sign(algorithm, key.signing(), message).await
}

/// The public half of the private key `key` holds as PEM, under
/// `algorithm`, as a DER `SubjectPublicKeyInfo`: what an ActivityPub actor
/// publishes as its `publicKeyPem`.
///
/// # Errors
///
/// [`CryptoError::Unread`] where `key` cannot be read as the key
/// `algorithm` takes, [`CryptoError::WrongKey`] where it is no private key
/// `algorithm` takes, and whatever `signer` refuses.
pub async fn public_half<G: Signer + ?Sized>(
    signer: &G,
    algorithm: Algorithm,
    key: &Secret<String>,
) -> Result<Vec<u8>, CryptoError> {
    let read = Key::read(algorithm, key)?;
    read.signing().fitting(algorithm)?;
    let Key::Private(private) = read else {
        return Err(CryptoError::WrongKey {
            algorithm,
            name: key.name().map(str::to_owned),
        });
    };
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
/// the key herald keeps as `key`: an HMAC's shared secret, or a public
/// key's bytes as [`PublicKey::raw`] reads them for the kind `algorithm`
/// takes, an Ed25519 key's 32 bytes or an RSA key's PKCS#1 `RSAPublicKey`.
/// A key that is none of these, and one `verifier` refuses, holds no
/// signature.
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
        let Ok(public) = PublicKey::raw(algorithm.key(), key) else {
            return false;
        };
        verifier
            .verify(algorithm, VerifyingKey::Public(&public), message, signature)
            .await
    };
    checked == Ok(true)
}

#[cfg(test)]
pub(crate) mod tests;
