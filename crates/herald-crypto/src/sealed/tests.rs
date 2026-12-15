use crypto_box::SecretKey;

use super::*;

fn value() -> Secret<String> {
    Secret::named(
        "HERALD_DISCORD_WEBHOOK",
        "https://discord.com/api/webhooks/1/canary",
    )
}

#[test]
fn a_sealed_box_opens_under_the_secret_half_alone_and_each_seal_is_new() {
    let secret = SecretKey::from([7_u8; PUBLIC_KEY_LENGTH]);
    let public = secret.public_key();
    let sealed = sealed_box(public.as_bytes(), &value()).unwrap();
    let again = sealed_box(public.as_bytes(), &value()).unwrap();
    assert_ne!(sealed, again);
    assert_eq!(sealed.len(), value().expose().len() + crypto_box::SEALBYTES);
    assert_eq!(secret.unseal(&sealed).unwrap(), value().expose().as_bytes());
    let other = SecretKey::from([8_u8; PUBLIC_KEY_LENGTH]);
    assert!(other.unseal(&sealed).is_err());
    let text = String::from_utf8_lossy(&sealed);
    assert!(!text.contains("canary"));
}

#[test]
fn a_key_of_another_length_is_refused_by_its_length() {
    assert_eq!(sealed_box(&[1; 31], &value()), Err(Unsealed::KeyLength(31)));
    assert_eq!(
        Unsealed::KeyLength(31).to_string(),
        "the public key is 31 bytes long, not the 32 of a Curve25519 key"
    );
    assert_eq!(
        Unsealed::Sealing.to_string(),
        "the sealed box could not be made"
    );
}
