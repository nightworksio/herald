//! How Web Crypto takes Lunarlight's keys, and the keys it publishes.

use std::fmt;

use lunarlight_crypto::{
    Algorithm, CryptoError, KeyKind, Material, PublicKey, SigningKey, VerifyingKey,
    decode_base64url,
};
use zeroize::Zeroizing;

/// How Web Crypto takes one key: the format its bytes are in, the
/// algorithm's name, and the hash it signs over, where it names one. Its
/// `Debug` shows the key's length alone.
#[derive(Clone, PartialEq, Eq)]
pub struct Imported {
    /// The format: `raw`, `pkcs8` or `spki`.
    pub format: &'static str,
    /// The algorithm's name.
    pub name: &'static str,
    /// The hash, where the algorithm takes one.
    pub hash: Option<&'static str>,
    /// The key's bytes, overwritten with zeroes when dropped.
    pub data: Zeroizing<Vec<u8>>,
}

impl fmt::Debug for Imported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Imported")
            .field("format", &self.format)
            .field("name", &self.name)
            .field("hash", &self.hash)
            .field("data", &format_args!("{} bytes", self.data.len()))
            .finish()
    }
}

const HMAC: &str = "HMAC";
const ED25519: &str = "Ed25519";
const RSA: &str = "RSASSA-PKCS1-v1_5";
const SHA_256: &str = "SHA-256";

/// Web Crypto's name of `algorithm` and the hash it signs over, where it
/// names one.
fn named(algorithm: Algorithm) -> Result<(&'static str, Option<&'static str>), CryptoError> {
    match algorithm {
        Algorithm::HmacSha256 => Ok((HMAC, Some(SHA_256))),
        Algorithm::Ed25519 => Ok((ED25519, None)),
        Algorithm::RsaPkcs1Sha256 => Ok((RSA, Some(SHA_256))),
        _ => Err(CryptoError::Unsupported { algorithm }),
    }
}

/// The key `key` signs with under `algorithm`: a shared secret's bytes as
/// they are, and a private key as its PKCS#8.
///
/// # Errors
///
/// [`CryptoError::WrongKey`] where `key` is not of the kind `algorithm`
/// takes, and [`CryptoError::Unsupported`] where `algorithm` is not HMAC-SHA256,
/// Ed25519 or RSA PKCS#1 v1.5 with SHA-256.
pub fn signing(algorithm: Algorithm, key: SigningKey<'_>) -> Result<Imported, CryptoError> {
    let (format, data) = match key.fitting(algorithm)? {
        SigningKey::Shared(shared) => ("raw", shared.secret().expose().clone()),
        SigningKey::Private(private) => ("pkcs8", private.pkcs8_der().expose().clone()),
    };
    let (name, hash) = named(algorithm)?;
    Ok(Imported {
        format,
        name,
        hash,
        data: Zeroizing::new(data),
    })
}

/// The algorithm a private key of `kind` is read under to give its public
/// half: Ed25519's, or RSA's; a key of another kind gives none here.
#[must_use]
pub const fn publishing(kind: KeyKind) -> Option<Algorithm> {
    match kind {
        KeyKind::Ed25519 => Some(Algorithm::Ed25519),
        KeyKind::Rsa => Some(Algorithm::RsaPkcs1Sha256),
        _ => None,
    }
}

/// The key a signature under `algorithm` is checked with: a shared secret
/// and an Ed25519 key's 32 bytes as they are, and an RSA key as the
/// `SubjectPublicKeyInfo` Web Crypto takes.
///
/// # Errors
///
/// As [`signing`] says.
pub fn verifying(algorithm: Algorithm, key: VerifyingKey<'_>) -> Result<Imported, CryptoError> {
    let (format, data) = match key.fitting(algorithm)? {
        VerifyingKey::Shared(shared) => ("raw", shared.secret().expose().clone()),
        VerifyingKey::Public(public) => match public.material() {
            Material::Ed25519(raw) => ("raw", raw.to_vec()),
            _ => ("spki", public.to_spki()),
        },
    };
    let (name, hash) = named(algorithm)?;
    Ok(Imported {
        format,
        name,
        hash,
        data: Zeroizing::new(data),
    })
}

/// The public members of a private key's JSON Web Key.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Jwk {
    /// An Ed25519 key's public point.
    pub x: Option<String>,
    /// An RSA key's modulus.
    pub n: Option<String>,
    /// An RSA key's public exponent.
    pub e: Option<String>,
}

/// The public key of the kind `kind` whose JSON Web Key is `jwk`: an
/// Ed25519 key's point, or an RSA key's modulus and exponent.
#[must_use]
pub fn published(kind: KeyKind, jwk: &Jwk) -> Option<PublicKey> {
    let member = |member: &Option<String>| decode_base64url(member.as_deref()?);
    match kind {
        KeyKind::Ed25519 => PublicKey::ed25519(&member(&jwk.x)?).ok(),
        KeyKind::Rsa => PublicKey::rsa(&member(&jwk.n)?, &member(&jwk.e)?).ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_crypto::{PrivateKey, SharedKey};
    use lunarlight_secret::Secret;

    use super::*;

    fn shared() -> SharedKey {
        SharedKey::from_text(&Secret::named("K", "Jefe")).unwrap()
    }

    fn ed25519() -> PrivateKey {
        PrivateKey::from_pem(&herald_testing::ed25519_key("ED", 7)).unwrap()
    }

    #[test]
    fn a_signing_key_is_its_secret_for_hmac_and_its_pkcs8_otherwise() {
        let shared = shared();
        let hmac = signing(Algorithm::HmacSha256, SigningKey::Shared(&shared)).unwrap();
        assert_eq!(
            hmac,
            Imported {
                format: "raw",
                name: "HMAC",
                hash: Some("SHA-256"),
                data: Zeroizing::new(b"Jefe".to_vec()),
            }
        );
        assert_eq!(
            format!("{hmac:?}"),
            "Imported { format: \"raw\", name: \"HMAC\", hash: Some(\"SHA-256\"), data: 4 bytes }"
        );
        let key = ed25519();
        let ed = signing(Algorithm::Ed25519, SigningKey::Private(&key)).unwrap();
        assert_eq!((ed.format, ed.name, ed.hash), ("pkcs8", "Ed25519", None));
        assert_eq!(*ed.data, *key.pkcs8_der().expose());
        let rsa = PrivateKey::from_pem(&herald_testing::rsa_key("RSA", 3)).unwrap();
        let rsa = signing(Algorithm::RsaPkcs1Sha256, SigningKey::Private(&rsa)).unwrap();
        assert_eq!(
            (rsa.format, rsa.name, rsa.hash),
            ("pkcs8", "RSASSA-PKCS1-v1_5", Some("SHA-256"))
        );
    }

    #[test]
    fn a_key_of_another_kind_is_the_wrong_key_and_another_algorithm_is_unsupported() {
        let key = ed25519();
        assert_eq!(
            signing(Algorithm::RsaPkcs1Sha256, SigningKey::Private(&key)),
            Err(CryptoError::WrongKey {
                algorithm: Algorithm::RsaPkcs1Sha256,
                name: Some("ED".to_owned())
            })
        );
        let shared = shared();
        assert_eq!(
            signing(Algorithm::HmacSha512, SigningKey::Shared(&shared)),
            Err(CryptoError::Unsupported {
                algorithm: Algorithm::HmacSha512
            })
        );
        assert_eq!(
            verifying(Algorithm::HmacSha512, VerifyingKey::Shared(&shared)),
            Err(CryptoError::Unsupported {
                algorithm: Algorithm::HmacSha512
            })
        );
        assert_eq!(
            verifying(Algorithm::Ed25519, VerifyingKey::Shared(&shared)),
            Err(CryptoError::WrongKey {
                algorithm: Algorithm::Ed25519,
                name: Some("K".to_owned())
            })
        );
    }

    #[test]
    fn a_verifying_key_is_raw_but_for_rsa_which_is_its_spki() {
        let shared = shared();
        let hmac = verifying(Algorithm::HmacSha256, VerifyingKey::Shared(&shared)).unwrap();
        assert_eq!((hmac.format, hmac.data.to_vec()), ("raw", b"Jefe".to_vec()));
        let public = PublicKey::ed25519(&[9; 32]).unwrap();
        let ed = verifying(Algorithm::Ed25519, VerifyingKey::Public(&public)).unwrap();
        assert_eq!((ed.format, ed.data.to_vec()), ("raw", vec![9; 32]));
        let public = PublicKey::rsa(&[0xC5; 256], &[1, 0, 1]).unwrap();
        let rsa = verifying(Algorithm::RsaPkcs1Sha256, VerifyingKey::Public(&public)).unwrap();
        assert_eq!(rsa.format, "spki");
        assert_eq!(*rsa.data, public.to_spki());
    }

    #[test]
    fn a_private_key_publishes_under_ed25519_or_rsa_alone() {
        assert_eq!(publishing(KeyKind::Ed25519), Some(Algorithm::Ed25519));
        assert_eq!(publishing(KeyKind::Rsa), Some(Algorithm::RsaPkcs1Sha256));
        assert_eq!(publishing(KeyKind::Shared), None);
    }

    #[test]
    fn a_published_key_is_built_from_its_jwk_s_public_members() {
        let ed = Jwk {
            x: Some("BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc".to_owned()),
            ..Jwk::default()
        };
        assert_eq!(
            published(KeyKind::Ed25519, &ed),
            Some(PublicKey::ed25519(&[7; 32]).unwrap())
        );
        let rsa = Jwk {
            n: Some("AQID".to_owned()),
            e: Some("AQAB".to_owned()),
            ..Jwk::default()
        };
        assert_eq!(
            published(KeyKind::Rsa, &rsa),
            Some(PublicKey::rsa(&[1, 2, 3], &[1, 0, 1]).unwrap())
        );
        assert_eq!(published(KeyKind::Shared, &rsa), None);
        assert_eq!(published(KeyKind::Ed25519, &Jwk::default()), None);
        assert_eq!(published(KeyKind::Rsa, &ed), None);
        let short = Jwk {
            x: Some("BwcH".to_owned()),
            ..Jwk::default()
        };
        assert_eq!(published(KeyKind::Ed25519, &short), None);
    }
}
