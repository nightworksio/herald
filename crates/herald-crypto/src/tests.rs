use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use herald_keys::{Public, subject};
use lunarlight_crypto::Curve;

use super::*;

/// A scheme as its crate writes it, for these tests.
const GITHUB: herald_core::Scheme = herald_core::Scheme {
    name: "github",
    signed: herald_core::Signed::Body {
        headers: &["X-Hub-Signature-256"],
        prefix: "sha256=",
    },
    key: herald_core::KeyForm::Bytes,
};

/// A scheme as its crate writes it, for these tests.
const ACTIVITYPUB: herald_core::Scheme = herald_core::Scheme {
    name: "activitypub",
    signed: herald_core::Signed::HttpSignature,
    key: herald_core::KeyForm::RsaPem,
};

const RSA: &str = include_str!("../fixtures/rsa-2048-pkcs8.test.hex");
const ROTATED: &str = include_str!("../fixtures/rsa-2048-pkcs8-rotated.test.hex");

fn pem(der: &[u8]) -> String {
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der)
    )
}

fn unhex(text: &str) -> Vec<u8> {
    herald_core::unhex(text.trim()).unwrap()
}

fn sign(
    algorithm: Algorithm,
    key: &Secret<String>,
    message: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    pollster::block_on(herald_ports::signature(
        &RingSigner::default(),
        algorithm,
        key,
        message,
    ))
}

fn verify(algorithm: Algorithm, key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    pollster::block_on(herald_ports::verified(
        &RingVerifier,
        algorithm,
        key,
        message,
        signature,
    ))
}

fn private(key: &Secret<String>) -> PrivateKey {
    PrivateKey::from_pem(key).unwrap()
}

#[test]
fn an_hmac_is_rfc_4231_s_and_verifies_only_for_its_message_and_key() {
    let key = Secret::named("K", "Jefe");
    let mac = sign(Algorithm::HmacSha256, &key, b"what do ya want for nothing?").unwrap();
    assert_eq!(
        herald_core::hex(&mac),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    assert!(verify(
        Algorithm::HmacSha256,
        b"Jefe",
        b"what do ya want for nothing?",
        &mac
    ));
    assert!(!verify(
        Algorithm::HmacSha256,
        b"Jefe",
        b"something else",
        &mac
    ));
    assert!(!verify(
        Algorithm::HmacSha256,
        b"other",
        b"what do ya want for nothing?",
        &mac
    ));
}

#[test]
fn an_ed25519_signature_verifies_under_its_public_key_only() {
    let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let pair = Ed25519KeyPair::from_pkcs8(document.as_ref()).unwrap();
    let key = Secret::named("ED", pem(document.as_ref()));
    let signature = sign(Algorithm::Ed25519, &key, b"hello").unwrap();
    assert!(verify(
        Algorithm::Ed25519,
        pair.public_key().as_ref(),
        b"hello",
        &signature
    ));
    assert!(!verify(
        Algorithm::Ed25519,
        pair.public_key().as_ref(),
        b"other",
        &signature
    ));
}

#[test]
fn an_rsa_key_github_hands_out_as_pkcs1_signs_as_its_pkcs8_does() {
    let der = unhex(RSA);
    let (inner, _) = herald_core::der::element(&der, herald_core::der::SEQUENCE).unwrap();
    let (_, inner) = herald_core::der::element(inner, herald_core::der::INTEGER).unwrap();
    let (_, inner) = herald_core::der::element(inner, herald_core::der::SEQUENCE).unwrap();
    let (pkcs1, _) = herald_core::der::element(inner, herald_core::der::OCTET_STRING).unwrap();
    let armoured = format!(
        "-----BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----\n",
        STANDARD.encode(pkcs1)
    );
    let pkcs8 = Secret::named("PKCS8", pem(&der));
    let github = Secret::named("PKCS1", armoured);
    assert_eq!(
        sign(Algorithm::RsaPkcs1Sha256, &github, b"hello").unwrap(),
        sign(Algorithm::RsaPkcs1Sha256, &pkcs8, b"hello").unwrap()
    );
}

#[test]
fn an_rsa_signature_verifies_under_its_public_key_only() {
    let der = unhex(RSA);
    let pair = RsaKeyPair::from_pkcs8(&der).unwrap();
    let key = Secret::named("RSA", pem(&der));
    let signature = sign(Algorithm::RsaPkcs1Sha256, &key, b"hello").unwrap();
    assert!(verify(
        Algorithm::RsaPkcs1Sha256,
        pair.public().as_ref(),
        b"hello",
        &signature
    ));
    assert!(!verify(
        Algorithm::RsaPkcs1Sha256,
        pair.public().as_ref(),
        b"other",
        &signature
    ));
}

#[test]
fn a_secret_that_holds_no_key_is_unread_and_named() {
    for (algorithm, value) in [
        (Algorithm::Ed25519, "not base64 at all!"),
        (Algorithm::Ed25519, "aGVsbG8="),
        (Algorithm::RsaPkcs1Sha256, "aGVsbG8="),
        (Algorithm::RsaPkcs1Sha256, "!!"),
    ] {
        let key = Secret::named("NOT_A_KEY", value);
        let refused = sign(algorithm, &key, b"m").unwrap_err();
        assert_eq!(
            refused,
            CryptoError::Unread(PrivateKey::from_pem(&key).unwrap_err()),
            "{algorithm:?} {value}"
        );
        assert!(
            refused
                .to_string()
                .starts_with("the key NOT_A_KEY cannot be read: "),
            "{refused}"
        );
    }
}

#[test]
fn a_key_of_another_kind_than_the_algorithm_takes_is_a_wrong_key_and_another_algorithm_is_unsupported()
 {
    let signer = RingSigner::default();
    let shared = SharedKey::from_text(&Secret::named("HMAC", "shared")).unwrap();
    let wrong = Err(CryptoError::WrongKey {
        algorithm: Algorithm::Ed25519,
        name: Some("HMAC".to_owned()),
    });
    assert_eq!(
        pollster::block_on(signer.sign(Algorithm::Ed25519, SigningKey::Shared(&shared), b"m")),
        wrong
    );
    let unsupported = Err(CryptoError::Unsupported {
        algorithm: Algorithm::HmacSha512,
    });
    assert_eq!(
        pollster::block_on(signer.sign(Algorithm::HmacSha512, SigningKey::Shared(&shared), b"m")),
        unsupported
    );
    let verify = |algorithm| {
        pollster::block_on(RingVerifier.verify(
            algorithm,
            VerifyingKey::Shared(&shared),
            b"m",
            b"s",
        ))
    };
    assert_eq!(
        verify(Algorithm::Ed25519),
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::Ed25519,
            name: Some("HMAC".to_owned()),
        })
    );
    assert_eq!(
        verify(Algorithm::HmacSha512),
        Err(CryptoError::Unsupported {
            algorithm: Algorithm::HmacSha512,
        })
    );
}

#[test]
fn a_key_ring_reads_no_pair_of_is_refused() {
    let refused = |name: &str| {
        Some(CryptoError::Refused {
            name: Some(name.to_owned()),
        })
    };
    let rsa = private(&herald_testing::rsa_key("FAKE", 4));
    let signer = RingSigner::default();
    assert_eq!(
        pollster::block_on(signer.sign(Algorithm::RsaPkcs1Sha256, SigningKey::Private(&rsa), b"m"))
            .err(),
        refused("FAKE")
    );
    assert_eq!(
        pollster::block_on(signer.public(&rsa)).err(),
        refused("FAKE")
    );
    let ec = ring::signature::EcdsaKeyPair::generate_pkcs8(
        &ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING,
        &SystemRandom::new(),
    )
    .unwrap();
    let ec = PrivateKey::from_pkcs8(Secret::named("EC", ec.as_ref().to_vec())).unwrap();
    assert_eq!(
        pollster::block_on(signer.public(&ec)).err(),
        Some(CryptoError::UnsupportedKey {
            kind: KeyKind::Ec(Curve::P256),
            name: Some("EC".to_owned())
        })
    );
}

#[test]
fn githubs_documented_delivery_verifies_and_a_changed_body_does_not() {
    let headers = [(
        "X-Hub-Signature-256",
        "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17",
    )];
    let now = jiff::Timestamp::UNIX_EPOCH;
    let secret = b"It's a Secret to Everybody";
    for (body, holds) in [
        (b"Hello, World!".as_slice(), true),
        (b"Hello, World?", false),
    ] {
        let claim = herald_core::claim(GITHUB, &headers, body, now, &herald_core::Inbound::DEFAULT)
            .unwrap();
        assert_eq!(
            verify(
                Algorithm::HmacSha256,
                secret,
                &claim.message,
                &claim.signatures[0]
            ),
            holds
        );
    }
}

const SPKI: &str = include_str!("../fixtures/rsa-2048-spki.test.pem");

#[test]
fn an_activity_signed_by_its_actors_key_verifies_through_the_pem_it_publishes() {
    let body = b"{\"type\":\"Follow\"}";
    let digest = format!(
        "SHA-256={}",
        STANDARD.encode(ring::digest::digest(&ring::digest::SHA256, body))
    );
    let date = "Fri, 15 Jan 2027 08:00:00 GMT";
    let signing = format!(
        "(request-target): post /inbox\nhost: herald.example\ndate: {date}\ndigest: {digest}"
    );
    let key = Secret::named("ACTOR", pem(&unhex(RSA)));
    let signed =
        STANDARD.encode(sign(Algorithm::RsaPkcs1Sha256, &key, signing.as_bytes()).unwrap());
    let signature = format!(
        r#"keyId="https://social.example/users/ana#main-key",algorithm="rsa-sha256",headers="(request-target) host date digest",signature="{signed}""#
    );
    let headers = [
        ("Host", "herald.example"),
        ("Date", date),
        ("Digest", digest.as_str()),
        ("Signature", signature.as_str()),
    ];
    let now = "2027-01-15T08:00:00Z".parse().unwrap();
    let public = herald_core::key(ACTIVITYPUB, SPKI).unwrap();
    for (body, holds) in [(body.as_slice(), true), (b"{\"type\":\"Undo\"}", false)] {
        let to = herald_core::Addressed {
            target: "post /inbox",
            audience: "herald.example",
        };
        match herald_core::activity_claim(to, &headers, body, now, &herald_core::Inbound::DEFAULT) {
            Ok(claim) => assert_eq!(
                verify(
                    Algorithm::RsaPkcs1Sha256,
                    &public,
                    &claim.message,
                    &claim.signatures[0]
                ),
                holds
            ),
            Err(refusal) => assert!(!holds, "{refusal}"),
        }
    }
}

fn public(algorithm: Algorithm, key: &Secret<String>) -> Result<Vec<u8>, CryptoError> {
    pollster::block_on(herald_ports::public_half(
        &RingSigner::default(),
        algorithm,
        key,
    ))
}

#[test]
fn a_public_key_is_published_as_a_subject_public_key_info() {
    let der = unhex(RSA);
    let rsa = public(Algorithm::RsaPkcs1Sha256, &Secret::named("RSA", pem(&der))).unwrap();
    assert_eq!(
        rsa,
        herald_keys::pem(SPKI, herald_keys::PUBLIC_KEY).unwrap(),
        "the key's own published PEM"
    );
    let seed = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let ed = Ed25519KeyPair::from_pkcs8(seed.as_ref()).unwrap();
    let published = public(Algorithm::Ed25519, &Secret::named("ED", pem(seed.as_ref()))).unwrap();
    assert_eq!(
        published,
        [
            &[
                0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00
            ][..],
            ed.public_key().as_ref()
        ]
        .concat()
    );
    for (algorithm, key) in [
        (Algorithm::HmacSha256, Secret::named("HMAC", "shared")),
        (Algorithm::Ed25519, Secret::named("RSA", pem(&der))),
    ] {
        assert_eq!(
            public(algorithm, &key),
            Err(CryptoError::WrongKey {
                algorithm,
                name: key.name().map(str::to_owned)
            })
        );
    }
    for algorithm in [Algorithm::RsaPkcs1Sha256, Algorithm::Ed25519] {
        let key = Secret::named("NOT_A_KEY", "nope");
        assert_eq!(
            public(algorithm, &key),
            Err(CryptoError::Unread(PrivateKey::from_pem(&key).unwrap_err()))
        );
    }
}

#[test]
fn an_rsa_key_is_parsed_once_per_name_and_read_again_by_a_new_signer() {
    let signer = RingSigner::default();
    let key = private(&Secret::named("RSA", pem(&unhex(RSA))));
    let rotated = private(&Secret::named("RSA", pem(&unhex(ROTATED))));
    let first = signer.rsa_pair(&key).unwrap();
    assert!(Arc::ptr_eq(&first, &signer.rsa_pair(&key).unwrap()));
    assert!(Arc::ptr_eq(&first, &signer.rsa_pair(&rotated).unwrap()));
    let published = |signer: &RingSigner, key: &PrivateKey| {
        pollster::block_on(signer.public(key)).unwrap().to_spki()
    };
    let fresh = RingSigner::default();
    assert_ne!(published(&fresh, &rotated), published(&signer, &rotated));
    assert_eq!(
        published(&fresh, &rotated),
        subject(
            Public::Rsa,
            RsaKeyPair::from_pkcs8(&unhex(ROTATED))
                .unwrap()
                .public()
                .as_ref()
        )
    );
    assert!(
        fresh
            .rsa_pair(&private(&herald_testing::rsa_key("UNPARSED", 4)))
            .is_none()
    );
    assert!(format!("{signer:?}").contains("RSA"));
}

#[test]
fn a_sealed_value_opens_only_under_its_key_purpose_and_bound_data_unchanged() {
    let signer = RingSigner::default();
    let key = Secret::named("APP", "the App's key");
    let with = Sealing::new;
    let seal = |key: &Secret<String>, sealing: Sealing<'_>, plain: &[u8]| {
        pollster::block_on(herald_ports::sealed_with(&signer, key, sealing, plain))
    };
    let open = |key: &Secret<String>, sealing: Sealing<'_>, sealed: &[u8]| {
        pollster::block_on(herald_ports::opened_with(&signer, key, sealing, sealed))
            .map(|plain| plain.expose().clone())
    };
    let token = with("token", b"bound");
    let sealed = seal(&key, token, b"ghs_minted").unwrap();
    assert_eq!(sealed.len(), 12 + 10 + 16);
    assert_ne!(seal(&key, token, b"ghs_minted").unwrap(), sealed);
    assert_eq!(open(&key, token, &sealed), Ok(b"ghs_minted".to_vec()));
    let refused = Err(CryptoError::Unsealed {
        name: Some("APP".to_owned()),
    });
    assert_eq!(open(&key, with("other", b"bound"), &sealed), refused);
    assert_eq!(open(&key, with("token", b"other"), &sealed), refused);
    assert_eq!(
        open(&Secret::named("APP", "another key"), token, &sealed),
        refused
    );
    let mut changed = sealed.clone();
    changed[20] ^= 1;
    assert_eq!(open(&key, token, &changed), refused);
    assert_eq!(open(&key, token, &sealed[..8]), refused);
    let web: Vec<u8> = (0..SEALED_ON_THE_WEB.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&SEALED_ON_THE_WEB[at..at + 2], 16).unwrap())
        .collect();
    assert_eq!(open(&key, token, &web), Ok(b"ghs_minted".to_vec()));
    let chacha = token.with_cipher(Cipher::ChaCha20Poly1305);
    let sealed = seal(&key, chacha, b"ghs_minted").unwrap();
    assert_eq!(open(&key, chacha, &sealed), Ok(b"ghs_minted".to_vec()));
    assert_eq!(open(&key, token, &sealed), refused);
    assert_eq!(open(&key, chacha, &web), refused);
}

/// `ghs_minted` sealed by Web Crypto under the key `the App's key` for
/// `token`, bound to `bound`, its nonce 0 to 11.
const SEALED_ON_THE_WEB: &str =
    "000102030405060708090a0b47ec349fd84f0dda1c482d086372fa4ec7df8ddeac7f830d93c1";

#[test]
fn random_bytes_are_drawn_anew_each_time_as_many_as_asked() {
    let signer = RingSigner::default();
    let first = signer.bytes(16).unwrap();
    assert_eq!(first.len(), 16);
    assert_ne!(signer.bytes(16).unwrap(), first);
    assert_eq!(signer.bytes(0), Ok(Vec::new()));
}

#[test]
fn a_draw_ring_cannot_make_says_ring_gave_no_bytes() {
    assert_eq!(
        unavailable(ring::error::Unspecified),
        RandomError::Unavailable {
            detail: "ring's SystemRandom gave no bytes".to_owned()
        }
    );
}
