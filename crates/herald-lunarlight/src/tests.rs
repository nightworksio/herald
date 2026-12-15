use super::*;

#[test]
fn each_algorithm_herald_names_crosses_either_way_and_no_other_does() {
    let named = [
        (
            Algorithm::HmacSha256,
            lunarlight_crypto::Algorithm::HmacSha256,
        ),
        (Algorithm::Ed25519, lunarlight_crypto::Algorithm::Ed25519),
        (
            Algorithm::RsaSha256,
            lunarlight_crypto::Algorithm::RsaPkcs1Sha256,
        ),
    ];
    for (heralds, lunarlights) in named {
        assert_eq!(algorithm_to_lunarlight(heralds), lunarlights);
        assert_eq!(algorithm_to_herald(lunarlights), Ok(heralds));
    }
    let others = lunarlight_crypto::Algorithm::ALL
        .into_iter()
        .filter(|algorithm| named.iter().all(|(_, known)| known != algorithm));
    assert_eq!(others.clone().count(), 15);
    for other in others {
        assert_eq!(
            algorithm_to_herald(other),
            Err(Unbridged::Algorithm),
            "{other}"
        );
    }
}

#[test]
fn a_sealing_crosses_either_way_whole() {
    let heralds = Sealing {
        purpose: "token",
        bound: b"record",
    };
    let lunarlights = lunarlight_crypto::Sealing::new("token", b"record");
    assert_eq!(sealing_to_lunarlight(heralds), lunarlights);
    assert_eq!(sealing_to_herald(lunarlights), Ok(heralds));
    assert_eq!(
        sealing_to_herald(lunarlights.with_cipher(lunarlight_crypto::Cipher::ChaCha20Poly1305)),
        Err(Unbridged::Cipher)
    );
}

#[test]
fn each_refusal_reads_as_a_sentence() {
    let said = [
        (
            Unbridged::Algorithm,
            "herald neither signs nor checks under the algorithm",
        ),
        (Unbridged::Cipher, "herald seals nothing with the cipher"),
    ];
    for (refusal, sentence) in said {
        assert_eq!(refusal.to_string(), sentence);
    }
}
