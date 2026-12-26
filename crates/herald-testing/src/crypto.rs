use lunarlight_crypto::{
    Algorithm, CryptoError, KeyKind, MOST_RSA_BYTES, Material, PrivateKey, PublicKey, Sealer,
    Sealing, SharedKey, Signer, SigningKey, Verifier, VerifyingKey,
    der::{Tag, integer, write},
};
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::Secret;

/// A signer whose signature spells out what was signed, with which key: the
/// algorithm, the key's bytes and the message, joined by `|`. A key's bytes
/// are a shared key's secret, an Ed25519 key's seed, which is its public key
/// here, and any other private key's PKCS#8. A key named `BAD` is refused.
#[derive(Debug, Clone, Copy, Default)]
pub struct FakeSigner;

/// [`FakeSigner`], whose HMACs are [`fake_mac`]s: as long as a real one, for
/// what holds a MAC to its length.
#[derive(Debug, Clone, Copy, Default)]
pub struct FakeMacs;

/// A verifier that accepts exactly the signatures [`FakeSigner`] makes for
/// the key it is handed, the Ed25519-sized ones [`fake_ed25519`] makes, and
/// the MACs [`fake_mac`] makes, as [`FakeMacs`] signs.
#[derive(Debug, Default)]
pub struct FakeVerifier;

/// The bytes of an Ed25519 signature.
const SIGNATURE_LENGTH: usize = 64;

/// The bytes of an HMAC-SHA256.
const MAC_LENGTH: usize = 32;

/// The DER of the `rsaEncryption` object identifier.
const RSA_ENCRYPTION: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];

/// The PEM of the PKCS#8 of the Ed25519 private key whose seed is 32 bytes
/// of `seed`: what [`FakeSigner`] publishes the seed of as its public half.
#[must_use]
pub fn ed25519_pem(seed: u8) -> String {
    let der = [
        &lunarlight_crypto::ED25519_PKCS8_PREFIX[..],
        &[seed; lunarlight_crypto::ED25519_LENGTH],
    ]
    .concat();
    lunarlight_crypto::pem::armour_private(&Secret::new(der))
        .expose()
        .clone()
}

/// [`ed25519_pem`] of `seed` in a secret named `name`.
#[must_use]
pub fn ed25519_key(name: &str, seed: u8) -> Secret<String> {
    Secret::named(name, ed25519_pem(seed))
}

/// The PKCS#8 of an RSA private key each of whose numbers but its public
/// exponent, 65537, is seven bytes of `seed` and a 1: written as an RSA key
/// is, a key of its own for each `seed`, and a key [`FakeSigner`] signs with
/// alone.
#[must_use]
pub fn rsa_der(seed: u8) -> Vec<u8> {
    let number = integer(&[seed, seed, seed, seed, seed, seed, seed, 1]);
    let exponent = integer(&[1, 0, 1]);
    let mut numbers = vec![integer(&[0]), number.clone(), exponent];
    numbers.extend(std::iter::repeat_n(number, 6));
    let parts: Vec<&[u8]> = numbers.iter().map(Vec::as_slice).collect();
    let pkcs1 = write(Tag::SEQUENCE, &parts);
    let algorithm = write(
        Tag::SEQUENCE,
        &[&write(Tag::OID, &[&RSA_ENCRYPTION]), &write(Tag::NULL, &[])],
    );
    write(
        Tag::SEQUENCE,
        &[
            &integer(&[0]),
            &algorithm,
            &write(Tag::OCTET_STRING, &[&pkcs1]),
        ],
    )
}

/// The PEM of [`rsa_der`] of `seed`.
#[must_use]
pub fn rsa_pem(seed: u8) -> String {
    lunarlight_crypto::pem::armour_private(&Secret::new(rsa_der(seed)))
        .expose()
        .clone()
}

/// [`rsa_pem`] of `seed` in a secret named `name`.
#[must_use]
pub fn rsa_key(name: &str, seed: u8) -> Secret<String> {
    Secret::named(name, rsa_pem(seed))
}

/// A stand-in for the Ed25519 signature of `message` by the key whose
/// public half is `key`: 64 bytes folded from both, so what checks a
/// signature's length takes it, and [`FakeVerifier`] accepts it for `key`
/// alone.
#[must_use]
pub fn fake_ed25519(key: &[u8], message: &[u8]) -> Vec<u8> {
    folded::<SIGNATURE_LENGTH>(key, message)
}

/// A stand-in for the HMAC-SHA256 of `message` under `key`: 32 bytes folded
/// from both.
#[must_use]
pub fn fake_mac(key: &[u8], message: &[u8]) -> Vec<u8> {
    folded::<MAC_LENGTH>(key, message)
}

/// `LENGTH` bytes folded from `key` and `message`.
fn folded<const LENGTH: usize>(key: &[u8], message: &[u8]) -> Vec<u8> {
    let mut folded = vec![0_u8; LENGTH];
    let signed = [key, message].concat();
    for (round, chunk) in (0_u8..=u8::MAX).cycle().zip(signed.chunks(LENGTH)) {
        for (slot, byte) in folded.iter_mut().zip(chunk) {
            *slot = slot.rotate_left(3) ^ byte ^ round;
        }
    }
    folded
}

fn spelled(algorithm: Algorithm, key: &[u8], message: &[u8]) -> Vec<u8> {
    [format!("{algorithm:?}").as_bytes(), key, message].join(&b'|')
}

/// The bytes a key it is handed holds: a shared key's secret, an Ed25519
/// key's seed and any other private key's PKCS#8.
fn held(key: SigningKey<'_>) -> Vec<u8> {
    match key {
        SigningKey::Shared(shared) => shared.secret().expose().clone(),
        SigningKey::Private(private) if private.kind() == KeyKind::Ed25519 => {
            seed(private).to_vec()
        }
        SigningKey::Private(private) => private.pkcs8_der().expose().clone(),
    }
}

/// The seed of the Ed25519 key `key`: the last 32 bytes of its PKCS#8.
fn seed(key: &PrivateKey) -> &[u8] {
    let der = key.pkcs8_der().expose();
    der.get(der.len().saturating_sub(lunarlight_crypto::ED25519_LENGTH)..)
        .unwrap_or_default()
}

/// The refusal of a key named `BAD`.
fn refused(name: Option<&str>) -> Option<CryptoError> {
    (name == Some("BAD")).then(|| CryptoError::Refused {
        name: name.map(str::to_owned),
    })
}

/// How many draws [`FakeSigner`] made from its generator in this process.
static DRAWN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

impl Random for FakeSigner {
    /// `bytes`, each the count of draws made before this one in the
    /// process, plus one.
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let drawn = DRAWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        bytes.fill(drawn.wrapping_add(1));
        Ok(())
    }
}

impl Signer for FakeSigner {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if let Some(refusal) = refused(key.name()) {
            return Err(refusal);
        }
        let key = key.fitting(algorithm)?;
        Ok(spelled(algorithm, &held(key), message))
    }

    /// An Ed25519 key's seed as its public key, as [`ed25519_key`] says, and
    /// any other key's PKCS#8 as an RSA modulus.
    async fn public(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        if let Some(refusal) = refused(key.name()) {
            return Err(refusal);
        }
        let der = key.pkcs8_der().expose();
        let public = match key.kind() {
            KeyKind::Ed25519 => PublicKey::ed25519(seed(key)),
            _ => PublicKey::rsa(
                der.get(..der.len().min(MOST_RSA_BYTES)).unwrap_or_default(),
                &[1, 0, 1],
            ),
        };
        let unread = CryptoError::Refused {
            name: key.name().map(str::to_owned),
        };
        public.ok().ok_or(unread)
    }
}

impl Random for FakeMacs {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        FakeSigner.fill(bytes)
    }
}

impl Signer for FakeMacs {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let signature = FakeSigner.sign(algorithm, key, message).await?;
        Ok(match algorithm {
            Algorithm::HmacSha256 => fake_mac(&held(key), message),
            _ => signature,
        })
    }

    async fn public(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        FakeSigner.public(key).await
    }
}

impl Sealer for FakeSigner {
    /// `sealed|`, the key's bytes, the purpose, the bound data and `plain`,
    /// joined by `|`.
    async fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if refused(key.name()).is_some() {
            return Err(CryptoError::Unsealable {
                name: key.name().map(str::to_owned),
            });
        }
        Ok([
            b"sealed",
            key.secret().expose().as_slice(),
            sealing.purpose.as_bytes(),
            sealing.bound,
            plain,
        ]
        .join(&b'|'))
    }

    /// What [`FakeSigner::seal`] sealed under `key` as `sealing` says.
    async fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        let head = [
            b"sealed",
            key.secret().expose().as_slice(),
            sealing.purpose.as_bytes(),
            sealing.bound,
            b"",
        ]
        .join(&b'|');
        sealed
            .strip_prefix(head.as_slice())
            .map(|plain| Secret::new(plain.to_vec()))
            .ok_or_else(|| CryptoError::Unsealed {
                name: key.name().map(str::to_owned),
            })
    }
}

impl Sealer for FakeMacs {
    async fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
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

impl Verifier for FakeVerifier {
    async fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        let key = match key.fitting(algorithm)? {
            VerifyingKey::Shared(shared) => shared.secret().expose().clone(),
            VerifyingKey::Public(public) => match public.material() {
                Material::Ed25519(raw) => raw.to_vec(),
                _ => public.to_pkcs1().unwrap_or_default(),
            },
        };
        Ok(spelled(algorithm, &key, message) == signature
            || (algorithm == Algorithm::Ed25519 && fake_ed25519(&key, message) == signature)
            || (algorithm == Algorithm::HmacSha256 && fake_mac(&key, message) == signature))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(algorithm: Algorithm, key: SigningKey<'_>) -> Result<Vec<u8>, CryptoError> {
        pollster::block_on(FakeSigner.sign(algorithm, key, b"m"))
    }

    fn verify(algorithm: Algorithm, key: VerifyingKey<'_>, signature: &[u8]) -> bool {
        pollster::block_on(FakeVerifier.verify(algorithm, key, b"m", signature)) == Ok(true)
    }

    fn private(key: &Secret<String>) -> PrivateKey {
        PrivateKey::from_pem(key).unwrap()
    }

    fn shared(name: &str, value: &str) -> SharedKey {
        SharedKey::from_text(&Secret::named(name, value)).unwrap()
    }

    #[test]
    fn each_draw_is_its_count_in_the_process_as_many_bytes_as_asked() {
        let first = FakeSigner.bytes(3).unwrap();
        assert_eq!(first.len(), 3);
        assert!(first.iter().all(|byte| *byte == first[0]));
        let next = FakeSigner.bytes(2).unwrap();
        assert_eq!(next, vec![first[0].wrapping_add(1); 2]);
    }

    #[test]
    fn the_verifier_accepts_a_fake_ed25519_signature_for_its_key_alone() {
        let signature = fake_ed25519(&[9; 32], b"m");
        assert_eq!(signature.len(), 64);
        let key = PublicKey::ed25519(&[9; 32]).unwrap();
        assert!(verify(
            Algorithm::Ed25519,
            VerifyingKey::Public(&key),
            &signature
        ));
        let other = PublicKey::ed25519(&[8; 32]).unwrap();
        assert!(!verify(
            Algorithm::Ed25519,
            VerifyingKey::Public(&other),
            &signature
        ));
        let hmac = shared("K", "key");
        assert!(!verify(
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&hmac),
            &signature
        ));
        assert_ne!(fake_ed25519(b"xy", b""), fake_ed25519(b"yx", b""));
        assert_ne!(fake_ed25519(&[0; 64], b""), fake_ed25519(&[0; 65], b""));
        let mut wrapped = vec![0; 63];
        wrapped.push(9);
        assert_eq!(fake_ed25519(&[1], &wrapped)[0], 0);
    }

    #[test]
    fn a_fake_mac_is_as_long_as_a_real_one_and_every_other_signature_is_the_signer_s() {
        let sign = |algorithm, key: SigningKey<'_>| {
            pollster::block_on(FakeMacs.sign(algorithm, key, b"m"))
        };
        let key = shared("KEY", "k");
        let mac = sign(Algorithm::HmacSha256, SigningKey::Shared(&key)).unwrap();
        assert_eq!((mac.len(), &mac), (32, &fake_mac(b"k", b"m")));
        assert_ne!(mac, fake_mac(b"x", b"m"));
        assert_ne!(mac, fake_mac(b"k", b"n"));
        assert!(
            sign(
                Algorithm::HmacSha256,
                SigningKey::Shared(&shared("BAD", "k"))
            )
            .is_err()
        );
        let private = private(&ed25519_key("K", 7));
        let signing = SigningKey::Private(&private);
        assert_eq!(
            sign(Algorithm::Ed25519, signing),
            pollster::block_on(FakeSigner.sign(Algorithm::Ed25519, signing, b"m"))
        );
        assert_eq!(
            pollster::block_on(FakeMacs.public(&private)),
            pollster::block_on(FakeSigner.public(&private))
        );
        assert!(FakeMacs.bytes(2).unwrap().iter().all(|byte| *byte != 0));
    }

    #[test]
    fn the_verifier_accepts_a_fake_mac_under_its_key_alone() {
        let key = shared("KEY", "k");
        let mac = fake_mac(b"k", b"m");
        assert!(verify(
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&key),
            &mac
        ));
        assert!(!verify(
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&shared("OTHER", "x")),
            &mac
        ));
        assert!(!verify(
            Algorithm::Ed25519,
            VerifyingKey::Public(&PublicKey::ed25519(&[9; 32]).unwrap()),
            &fake_mac(&[9; 32], b"m")
        ));
    }

    #[test]
    fn fake_macs_seal_and_open_as_the_signer_does() {
        let key = shared("KEY", "k");
        let sealing = Sealing::new("p", b"b");
        let sealed = pollster::block_on(FakeMacs.seal(&key, sealing, b"m")).unwrap();
        assert_eq!(
            sealed,
            pollster::block_on(FakeSigner.seal(&key, sealing, b"m")).unwrap()
        );
        let opened = pollster::block_on(FakeMacs.open(&key, sealing, &sealed)).unwrap();
        assert_eq!(opened.expose(), b"m");
        assert!(pollster::block_on(FakeMacs.open(&key, sealing, b"x")).is_err());
    }

    #[test]
    fn the_verifier_accepts_the_signers_signature_and_nothing_else() {
        let key = shared("KEY", "k");
        let signature = sign(Algorithm::HmacSha256, SigningKey::Shared(&key)).unwrap();
        assert_eq!(signature, b"HmacSha256|k|m");
        assert!(verify(
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&key),
            &signature
        ));
        let other = shared("KEY", "x");
        assert!(!verify(
            Algorithm::HmacSha256,
            VerifyingKey::Shared(&other),
            &signature
        ));
        let rsa = PublicKey::rsa(&[0xC5; 256], &[1, 0, 1]).unwrap();
        let pkcs1 = rsa.to_pkcs1().unwrap();
        let signed = spelled(Algorithm::RsaPkcs1Sha256, &pkcs1, b"m");
        assert!(verify(
            Algorithm::RsaPkcs1Sha256,
            VerifyingKey::Public(&rsa),
            &signed
        ));
        assert_eq!(
            pollster::block_on(FakeVerifier.verify(
                Algorithm::Ed25519,
                VerifyingKey::Shared(&key),
                b"m",
                &signature
            )),
            Err(CryptoError::WrongKey {
                algorithm: Algorithm::Ed25519,
                name: Some("KEY".to_owned())
            })
        );
    }

    #[test]
    fn a_private_key_signs_as_its_pkcs8_and_only_under_its_own_algorithm() {
        let ed = private(&ed25519_key("ED", 7));
        assert_eq!(
            sign(Algorithm::Ed25519, SigningKey::Private(&ed)),
            Ok([b"Ed25519|".as_slice(), &[7; 32], b"|m"].concat())
        );
        assert_eq!(
            sign(Algorithm::RsaPkcs1Sha256, SigningKey::Private(&ed)),
            Err(CryptoError::WrongKey {
                algorithm: Algorithm::RsaPkcs1Sha256,
                name: Some("ED".to_owned())
            })
        );
        let rsa = private(&rsa_key("RSA", 4));
        assert_eq!(rsa.kind(), KeyKind::Rsa);
        assert_eq!(rsa.pkcs8_der().expose(), &rsa_der(4));
        assert_eq!(
            sign(Algorithm::RsaPkcs1Sha256, SigningKey::Private(&rsa)),
            Ok([b"RsaPkcs1Sha256|".as_slice(), &rsa_der(4), b"|m"].concat())
        );
        assert_ne!(rsa_der(2), rsa_der(3));
    }

    #[test]
    fn the_public_half_is_an_ed25519_seed_or_the_pkcs8_as_a_modulus_and_a_bad_key_has_none() {
        let ed = private(&ed25519_key("ED", 7));
        let public = pollster::block_on(FakeSigner.public(&ed)).unwrap();
        assert_eq!(public, PublicKey::ed25519(&[7; 32]).unwrap());
        let rsa = private(&rsa_key("RSA", 4));
        let public = pollster::block_on(FakeSigner.public(&rsa)).unwrap();
        assert_eq!(
            public,
            PublicKey::rsa(rsa.pkcs8_der().expose(), &[1, 0, 1]).unwrap()
        );
        let bad = private(&ed25519_key("BAD", 7));
        let refused = Some(CryptoError::Refused {
            name: Some("BAD".to_owned()),
        });
        assert_eq!(pollster::block_on(FakeSigner.public(&bad)).err(), refused);
        assert_eq!(
            sign(Algorithm::Ed25519, SigningKey::Private(&bad)).err(),
            refused
        );
    }

    #[test]
    fn a_sealed_value_spells_its_key_and_purpose_and_opens_only_under_them() {
        let key = shared("KEY", "k");
        let with = Sealing::new;
        let sealed = pollster::block_on(FakeSigner.seal(&key, with("p", b"b"), b"plain")).unwrap();
        assert_eq!(sealed, b"sealed|k|p|b|plain");
        assert_eq!(
            pollster::block_on(FakeSigner.open(&key, with("p", b"b"), &sealed))
                .unwrap()
                .expose()
                .as_slice(),
            b"plain"
        );
        let unsealed = Some(CryptoError::Unsealed {
            name: Some("KEY".to_owned()),
        });
        assert_eq!(
            pollster::block_on(FakeSigner.open(&key, with("p", b"c"), &sealed)).err(),
            unsealed
        );
        assert_eq!(
            pollster::block_on(FakeSigner.open(&key, with("other", b"b"), &sealed)).err(),
            unsealed
        );
        let bad = shared("BAD", "k");
        assert_eq!(
            pollster::block_on(FakeSigner.seal(&bad, with("p", b"b"), b"plain")),
            Err(CryptoError::Unsealable {
                name: Some("BAD".to_owned())
            })
        );
    }
}
