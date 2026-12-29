//! The Ed25519 public key a `SubjectPublicKeyInfo` holds, whichever library
//! signs with its private half.

use lunarlight_crypto::{ED25519_LENGTH, Material, PublicKey};

/// The 32 bytes of the Ed25519 public key the `SubjectPublicKeyInfo`
/// `spki` holds, where it holds one.
#[must_use]
pub fn ed25519_of(spki: &[u8]) -> Option<[u8; ED25519_LENGTH]> {
    match PublicKey::from_spki(spki).ok()?.material() {
        Material::Ed25519(key) => Some(*key),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ed25519_key_is_read_back_from_its_subject_and_nothing_else_is() {
        let ed = PublicKey::ed25519(&[7; 32]).unwrap();
        assert_eq!(ed25519_of(&ed.to_spki()), Some([7; 32]));
        let rsa = PublicKey::rsa(&[0xc5; 256], &[1, 0, 1]).unwrap();
        assert_eq!(ed25519_of(&rsa.to_spki()), None);
        assert_eq!(ed25519_of(&[0x30]), None);
    }
}
