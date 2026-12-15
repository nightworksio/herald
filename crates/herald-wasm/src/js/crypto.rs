use std::future::Future;

use js_sys::{Array, Reflect, Uint8Array};
use lunarlight_crypto::{
    Algorithm, Cipher, CryptoError, KeyKind, NONCE_LENGTH, PrivateKey, PublicKey, Sealer, Sealing,
    SharedKey, Signer, SigningKey, Verifier, VerifyingKey,
};
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::Secret;
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast as _, JsValue};
use zeroize::Zeroizing;

use super::bindings::Subtle;
use super::{bytes, member, object, settled};
use crate::keys::{Imported, Jwk, published, publishing, signing, verifying};

/// The host's Web Crypto.
fn subtle() -> Result<Subtle, String> {
    let crypto = Reflect::get(&js_sys::global(), &JsValue::from_str("crypto"))
        .ok()
        .filter(JsValue::is_object)
        .ok_or_else(|| "this host has no Web Crypto".to_owned())?;
    Ok(member(&crypto, "subtle").unchecked_into())
}

fn algorithm(imported: &Imported) -> JsValue {
    match imported.hash {
        Some(hash) => object(&[("name", imported.name.into()), ("hash", hash.into())]),
        None => object(&[("name", imported.name.into())]),
    }
}

/// `imported` as a Web Crypto key for `usage`, exportable where `exported`.
async fn key(
    subtle: &Subtle,
    imported: &Imported,
    usage: &str,
    exported: bool,
) -> Result<JsValue, String> {
    let data = Uint8Array::from(imported.data.as_slice());
    let usages = Array::of1(&JsValue::from_str(usage));
    settled(subtle.import_key(
        imported.format,
        &data,
        &algorithm(imported),
        exported,
        &usages,
    ))
    .await
}

async fn signed(imported: &Imported, message: &[u8]) -> Option<Vec<u8>> {
    let subtle = subtle().ok()?;
    let made = key(&subtle, imported, "sign", false).await.ok()?;
    let message = Uint8Array::from(message);
    let signature = settled(subtle.sign(&algorithm(imported), &made, &message))
        .await
        .ok()?;
    Some(bytes(&signature))
}

async fn public_half(imported: &Imported, kind: KeyKind) -> Option<PublicKey> {
    let subtle = subtle().ok()?;
    let made = key(&subtle, imported, "sign", true).await.ok()?;
    let jwk = settled(subtle.export_key("jwk", &made)).await.ok()?;
    let read = |name: &str| member(&jwk, name).as_string();
    published(
        kind,
        &Jwk {
            x: read("x"),
            n: read("n"),
            e: read("e"),
        },
    )
}

/// The AES-256-GCM key HKDF-SHA256 derives from `key` with `info`, for
/// `usage`.
async fn sealing(subtle: &Subtle, key: &[u8], info: &[u8], usage: &str) -> Result<JsValue, String> {
    let raw = Uint8Array::from(key);
    let base = settled(subtle.import_key(
        "raw",
        &raw,
        &object(&[("name", "HKDF".into())]),
        false,
        &Array::of1(&JsValue::from_str("deriveKey")),
    ))
    .await?;
    let hkdf = object(&[
        ("name", "HKDF".into()),
        ("hash", "SHA-256".into()),
        ("salt", Uint8Array::new_with_length(0).into()),
        ("info", Uint8Array::from(info).into()),
    ]);
    let aes = object(&[("name", "AES-GCM".into()), ("length", 256.into())]);
    settled(subtle.derive_key(
        &hkdf,
        &base,
        &aes,
        false,
        &Array::of1(&JsValue::from_str(usage)),
    ))
    .await
}

/// AES-GCM under the nonce `nonce`, bound to `bound`.
fn gcm(nonce: &Uint8Array, bound: &[u8]) -> JsValue {
    object(&[
        ("name", "AES-GCM".into()),
        ("iv", nonce.into()),
        ("additionalData", Uint8Array::from(bound).into()),
    ])
}

/// `length` bytes from the host's `crypto.getRandomValues`.
fn drawn(length: usize) -> Option<Uint8Array> {
    let crypto = Reflect::get(&js_sys::global(), &JsValue::from_str("crypto")).ok()?;
    let bytes = Uint8Array::new_with_length(u32::try_from(length).ok()?);
    let random: js_sys::Function = member(&crypto, "getRandomValues").dyn_into().ok()?;
    random.call1(&crypto, &bytes).ok()?;
    Some(bytes)
}

/// What a sealing under AES-256-GCM needs, owned: the key's bytes, the
/// HKDF info and the bound data.
struct Held {
    key: Zeroizing<Vec<u8>>,
    info: Vec<u8>,
    bound: Vec<u8>,
}

impl Held {
    /// What sealing `sealing` under `key` needs; nothing where it names a
    /// cipher Web Crypto does not offer: any but AES-256-GCM.
    fn of(key: &SharedKey, sealing: Sealing<'_>) -> Option<Self> {
        (sealing.cipher == Cipher::Aes256Gcm).then(|| Self {
            key: Zeroizing::new(key.secret().expose().clone()),
            info: sealing.info().concat(),
            bound: sealing.bound.to_vec(),
        })
    }
}

async fn sealed(held: &Held, plain: &[u8]) -> Option<Vec<u8>> {
    let subtle = subtle().ok()?;
    let made = sealing(&subtle, &held.key, &held.info, "encrypt")
        .await
        .ok()?;
    let nonce = drawn(NONCE_LENGTH)?;
    let sealed =
        settled(subtle.encrypt(&gcm(&nonce, &held.bound), &made, &Uint8Array::from(plain)))
            .await
            .ok()?;
    Some([nonce.to_vec(), bytes(&sealed)].concat())
}

async fn opened(held: &Held, sealed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, ciphered) = sealed.split_at_checked(NONCE_LENGTH)?;
    let subtle = subtle().ok()?;
    let made = sealing(&subtle, &held.key, &held.info, "decrypt")
        .await
        .ok()?;
    let plain = settled(subtle.decrypt(
        &gcm(&Uint8Array::from(nonce), &held.bound),
        &made,
        &Uint8Array::from(ciphered),
    ))
    .await
    .ok()?;
    Some(bytes(&plain))
}

/// Signs, seals and draws with the host's Web Crypto: HMAC under a shared
/// key's bytes, Ed25519 or RSA under a private key's PKCS#8, AES-256-GCM
/// sealing, and `crypto.getRandomValues`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WebSigner;

/// Verifies with the host's Web Crypto: HMAC under the shared key, Ed25519
/// under its 32-byte public key, and RSA under its
/// `SubjectPublicKeyInfo`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WebVerifier;

/// The refusal of the key `name`, as Web Crypto here did not take it.
fn refused(name: Option<&str>) -> CryptoError {
    CryptoError::Refused {
        name: name.map(str::to_owned),
    }
}

impl Signer for WebSigner {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        let imported = signing(algorithm, key);
        let refusal = refused(key.name());
        let message = message.to_vec();
        SendWrapper::new(async move { signed(&imported?, &message).await.ok_or(refusal) })
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        let kind = key.kind();
        let refusal = refused(key.name());
        let imported = publishing(kind)
            .and_then(|algorithm| signing(algorithm, SigningKey::Private(key)).ok());
        SendWrapper::new(async move {
            match imported {
                Some(imported) => public_half(&imported, kind).await.ok_or(refusal),
                None => Err(refusal),
            }
        })
    }
}

impl Sealer for WebSigner {
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        let held = Held::of(key, sealing);
        let unsealable = CryptoError::Unsealable {
            name: key.name().map(str::to_owned),
        };
        let plain = Zeroizing::new(plain.to_vec());
        SendWrapper::new(async move {
            match held {
                Some(held) => sealed(&held, &plain).await.ok_or(unsealable),
                None => Err(unsealable),
            }
        })
    }

    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        let held = Held::of(key, sealing);
        let unsealed = CryptoError::Unsealed {
            name: key.name().map(str::to_owned),
        };
        let sealed = sealed.to_vec();
        SendWrapper::new(async move {
            match held {
                Some(held) => opened(&held, &sealed)
                    .await
                    .map(Secret::new)
                    .ok_or(unsealed),
                None => Err(unsealed),
            }
        })
    }
}

impl Random for WebSigner {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let drawn = drawn(bytes.len()).ok_or_else(|| RandomError::Unavailable {
            detail: "this host's crypto.getRandomValues gave no bytes".to_owned(),
        })?;
        drawn.copy_to(bytes);
        Ok(())
    }
}

impl Verifier for WebVerifier {
    fn verify(
        &self,
        algorithm_used: Algorithm,
        key_held: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        let imported = verifying(algorithm_used, key_held);
        let message = message.to_vec();
        let signature = signature.to_vec();
        SendWrapper::new(async move {
            let imported = imported?;
            let Ok(subtle) = subtle() else {
                return Ok(false);
            };
            let Ok(made) = key(&subtle, &imported, "verify", false).await else {
                return Ok(false);
            };
            let checked = subtle.verify(
                &algorithm(&imported),
                &made,
                &Uint8Array::from(signature.as_slice()),
                &Uint8Array::from(message.as_slice()),
            );
            Ok(settled(checked)
                .await
                .ok()
                .and_then(|valid| valid.as_bool())
                == Some(true))
        })
    }
}
