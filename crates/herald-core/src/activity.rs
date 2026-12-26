//! How an activity names its body and its algorithm, and an actor its key
//! (ADR-0004, ADR-0007).

use lunarlight_crypto::{Digest, encode_base64};

/// `body`'s SHA-256, in base64, as `Digest: SHA-256=<it>` carries it.
#[must_use]
pub(crate) fn body_sha256(body: &[u8]) -> String {
    encode_base64(Digest::of(body).as_bytes())
}

/// The algorithm an activity is signed with, as its `Signature` header names
/// it.
pub(crate) const RSA_SHA256: &str = "rsa-sha256";

/// The DER `SubjectPublicKeyInfo` `der` as PEM, as an actor's
/// `publicKeyPem` publishes it.
#[must_use]
pub fn public_pem(der: &[u8]) -> String {
    lunarlight_crypto::pem::armour(crate::der::PUBLIC_KEY, der).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_public_key_is_written_in_lines_of_sixty_four() {
        let pem = public_pem(&[1; 70]);
        let lines: Vec<&str> = pem.lines().collect();
        assert_eq!(lines[0], "-----BEGIN PUBLIC KEY-----");
        assert_eq!(lines[1].len(), 64);
        assert_eq!(lines[2].len(), 32);
        assert_eq!(lines[3], "-----END PUBLIC KEY-----");
        assert!(pem.ends_with("-----\n"));
        assert_eq!(public_pem(&[]).lines().count(), 2);
    }
}
