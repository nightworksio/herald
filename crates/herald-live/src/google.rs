use lunarlight_crypto::encode_base64url;
use ring::rand::SystemRandom;
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::pki_types::pem::PemObject as _;
use serde_json::{Value, json};

use crate::check::Failure;
use crate::env::Secret;
use crate::http::{Api, Body};

/// Where a service account's signed assertion is exchanged for a token.
const TOKEN: &str = "https://oauth2.googleapis.com/token";
/// The grant a signed assertion is exchanged under.
const JWT_BEARER: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";
/// How long an assertion is good for, in seconds: the most Google takes.
const LIFETIME: i64 = 3600;

/// A Google Workspace service account that acts for the domain's users by
/// domain-wide delegation.
pub(crate) struct ServiceAccount {
    pub(crate) address: String,
    pub(crate) key: Secret,
}

impl ServiceAccount {
    /// An access token acting for `user` with `scope`.
    pub(crate) fn token(&self, user: &str, scope: &str) -> Result<String, Failure> {
        let now = jiff::Timestamp::now().as_second();
        let header = encode_base64url(
            json!({ "alg": "RS256", "typ": "JWT" })
                .to_string()
                .as_bytes(),
        );
        let claims = encode_base64url(
            json!({
                "iss": self.address,
                "sub": user,
                "scope": scope,
                "aud": TOKEN,
                "iat": now,
                "exp": now + LIFETIME,
            })
            .to_string()
            .as_bytes(),
        );
        let signed = format!("{header}.{claims}");
        let signature = sign(&self.key, signed.as_bytes())?;
        let assertion = format!("{signed}.{}", encode_base64url(&signature));
        let answer = Api::new(TOKEN)?
            .send(
                "POST",
                "",
                &[],
                Body::Form(&[("grant_type", JWT_BEARER), ("assertion", &assertion)]),
            )?
            .ok()?
            .json()?;
        answer
            .pointer("/access_token")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| Failure::new("Google's token answer holds no access_token"))
    }
}

/// `message` signed with RS256 under the PEM `key`, written as a key
/// file's `private_key` holds it, its line breaks escaped or not.
fn sign(key: &Secret, message: &[u8]) -> Result<Vec<u8>, Failure> {
    let der = pkcs8(key.expose())
        .ok_or_else(|| Failure::new(format!("{} holds no PKCS #8 PEM private key", key.name())))?;
    let pair = RsaKeyPair::from_pkcs8(&der)
        .map_err(|_| Failure::new(format!("{} holds no RSA private key", key.name())))?;
    let mut signature = vec![0; pair.public().modulus_len()];
    pair.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        message,
        &mut signature,
    )
    .map_err(|_| Failure::new(format!("nothing could be signed with {}", key.name())))?;
    Ok(signature)
}

/// The DER of a PKCS #8 PEM private key, its line breaks written as `\n`
/// as a key file's JSON holds them, or not.
fn pkcs8(pem: &str) -> Option<Vec<u8>> {
    let pem = pem.replace("\\n", "\n");
    PrivatePkcs8KeyDer::from_pem_slice(pem.as_bytes())
        .ok()
        .map(|key| key.secret_pkcs8_der().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_file_s_pem_reads_as_its_der_escaped_or_not() {
        let key = rcgen::KeyPair::generate().unwrap();
        let pem = key.serialize_pem();
        assert_eq!(pkcs8(&pem), Some(key.serialize_der()));
        assert_eq!(pkcs8(&pem.replace('\n', "\\n")), Some(key.serialize_der()));
        assert_eq!(pkcs8("no key"), None);
    }
}
