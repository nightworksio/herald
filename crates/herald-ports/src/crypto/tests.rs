#![allow(
    clippy::unused_async_trait_impl,
    reason = "a fake answers at once, and is written as the async trait it fakes"
)]

use lunarlight_crypto::{PrivateKey, SigningKey, encode_base64};

use super::*;

/// The PKCS#8 of an Ed25519 key before its 32-byte seed (RFC 8410).
const ED25519_PKCS8: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

/// The PEM of the Ed25519 key whose seed is 32 sevens, in a secret named
/// `ED`.
pub(crate) fn ed25519() -> Secret<String> {
    let der = [&ED25519_PKCS8[..], &[7; 32]].concat();
    Secret::named(
        "ED",
        format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            encode_base64(&der)
        ),
    )
}

/// The bytes a key it is handed holds: a shared key's secret, a private
/// key's PKCS#8, and a public key's `SubjectPublicKeyInfo`.
fn held(key: SigningKey<'_>) -> Vec<u8> {
    match key {
        SigningKey::Shared(shared) => shared.secret().expose().clone(),
        SigningKey::Private(private) => private.pkcs8_der().expose().clone(),
    }
}

/// Signs, seals and checks by spelling out what it is handed.
struct Echo;

impl Signer for Echo {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        Ok([format!("{algorithm:?}").as_bytes(), &held(key), message].concat())
    }

    async fn public(&self, _: &PrivateKey) -> Result<PublicKey, CryptoError> {
        PublicKey::ed25519(&[9; 32]).map_err(|_| CryptoError::Refused { name: None })
    }
}

impl Sealer for Echo {
    async fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        Ok([key.secret().expose(), sealing.purpose.as_bytes(), plain].concat())
    }

    async fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        let head = [key.secret().expose(), sealing.purpose.as_bytes()].concat();
        sealed
            .strip_prefix(head.as_slice())
            .map(|plain| Secret::new(plain.to_vec()))
            .ok_or(CryptoError::Unsealed { name: None })
    }
}

impl Verifier for Echo {
    async fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        let key = match key {
            VerifyingKey::Shared(shared) => shared.secret().expose().clone(),
            VerifyingKey::Public(public) => public.to_spki(),
        };
        if signature == b"refused" {
            return Err(CryptoError::Unsupported { algorithm });
        }
        Ok([key.as_slice(), message].concat() == signature)
    }
}

fn wrong(algorithm: Algorithm, name: &str) -> CryptoError {
    CryptoError::WrongKey {
        algorithm,
        name: Some(name.to_owned()),
    }
}

#[test]
fn a_shared_secret_signs_as_its_text_and_an_empty_one_is_no_key() {
    let key = Secret::named("K", "k");
    assert_eq!(
        pollster::block_on(signature(&Echo, Algorithm::HmacSha256, &key, b"m")),
        Ok(b"HmacSha256km".to_vec())
    );
    assert_eq!(
        pollster::block_on(signature(
            &Echo,
            Algorithm::HmacSha256,
            &Secret::named("E", ""),
            b"m"
        )),
        Err(CryptoError::Unread(
            SharedKey::from_text(&Secret::named("E", "")).unwrap_err()
        ))
    );
}

#[test]
fn a_private_key_signs_as_the_pkcs8_its_pem_holds_and_text_is_no_key() {
    let der = [&ED25519_PKCS8[..], &[7; 32]].concat();
    assert_eq!(
        pollster::block_on(signature(&Echo, Algorithm::Ed25519, &ed25519(), b"m")),
        Ok([b"Ed25519".as_slice(), &der, b"m"].concat())
    );
    assert_eq!(
        pollster::block_on(signature(
            &Echo,
            Algorithm::Ed25519,
            &Secret::named("TEXT", "k"),
            b"m"
        )),
        Err(CryptoError::Unread(
            PrivateKey::from_pem(&Secret::named("TEXT", "k")).unwrap_err()
        ))
    );
}

#[test]
fn a_public_half_is_published_as_a_subject_public_key_info_under_its_own_algorithm_alone() {
    let published = pollster::block_on(public_half(&Echo, Algorithm::Ed25519, &ed25519()));
    assert_eq!(
        published,
        Ok(PublicKey::ed25519(&[9; 32]).unwrap().to_spki())
    );
    assert_eq!(
        pollster::block_on(public_half(&Echo, Algorithm::RsaPkcs1Sha256, &ed25519())),
        Err(wrong(Algorithm::RsaPkcs1Sha256, "ED"))
    );
    assert_eq!(
        pollster::block_on(public_half(
            &Echo,
            Algorithm::HmacSha256,
            &Secret::named("HMAC", "shared")
        )),
        Err(wrong(Algorithm::HmacSha256, "HMAC"))
    );
}

#[test]
fn a_value_is_sealed_and_opened_under_its_secret_s_text_and_not_under_an_empty_one() {
    let key = Secret::named("K", "k");
    let sealing = Sealing::new("p", b"b");
    let sealed = pollster::block_on(sealed_with(&Echo, &key, sealing, b"plain")).unwrap();
    assert_eq!(sealed, b"kpplain");
    let opened = pollster::block_on(opened_with(&Echo, &key, sealing, &sealed)).unwrap();
    assert_eq!(opened.expose().as_slice(), b"plain");
    let empty = Secret::named("E", "");
    let name = Some("E".to_owned());
    assert_eq!(
        pollster::block_on(sealed_with(&Echo, &empty, sealing, b"plain")),
        Err(CryptoError::Unsealable { name: name.clone() })
    );
    assert_eq!(
        pollster::block_on(opened_with(&Echo, &empty, sealing, &sealed)).err(),
        Some(CryptoError::Unsealed { name })
    );
}

#[test]
fn a_signature_is_checked_under_the_key_herald_keeps_and_holds_nowhere_else() {
    let check = |algorithm, key: &[u8], signature: &[u8]| {
        pollster::block_on(verified(&Echo, algorithm, key, b"m", signature))
    };
    assert!(check(Algorithm::HmacSha256, b"k", b"km"));
    assert!(!check(Algorithm::HmacSha256, b"k", b"xm"));
    assert!(!check(Algorithm::HmacSha256, b"", b"m"));
    let ed = PublicKey::ed25519(&[9; 32]).unwrap().to_spki();
    assert!(check(
        Algorithm::Ed25519,
        &[9; 32],
        &[ed.as_slice(), b"m"].concat()
    ));
    assert!(!check(Algorithm::Ed25519, &[9; 31], b"m"));
    let rsa = PublicKey::rsa(&[0xC5; 256], &[1, 0, 1]).unwrap();
    let pkcs1 = rsa.to_pkcs1().unwrap();
    let signed = [rsa.to_spki().as_slice(), b"m"].concat();
    assert!(check(Algorithm::RsaPkcs1Sha256, &pkcs1, &signed));
    assert!(!check(Algorithm::RsaPkcs1Sha256, b"not pkcs1", &signed));
    assert!(!check(Algorithm::EcdsaP256Sha256, &pkcs1, &signed));
    assert!(!check(Algorithm::HmacSha256, b"k", b"refused"));
}
