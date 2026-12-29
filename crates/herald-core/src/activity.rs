//! How an actor publishes its key (ADR-0004).

/// The label of a `SubjectPublicKeyInfo`'s PEM block.
const PUBLIC_KEY: &str = "PUBLIC KEY";

/// The DER `SubjectPublicKeyInfo` `der` as PEM, as an actor's
/// `publicKeyPem` publishes it.
#[must_use]
pub fn public_pem(der: &[u8]) -> String {
    lunarlight_crypto::pem::armour(PUBLIC_KEY, der).unwrap_or_default()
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
