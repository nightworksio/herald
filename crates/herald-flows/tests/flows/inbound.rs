use herald_flows::{Addressed, Checking, Keys, Rejected, Verified, activity_verified};
use herald_ports::{Keyring, KnownKey, StoreError};
use herald_records::MemoryKeyring;
use herald_testing::FakeVerifier;
use jiff::Timestamp;
use lunarlight_crypto::{
    Algorithm, CryptoError, Curve, Framing, Parts, PublicKey, Verifier, VerifyingKey,
    encode_base64, encode_hex,
};

use crate::harness::keys_in;

pub(crate) fn checking(now: Timestamp) -> Checking<'static> {
    Checking {
        now,
        bounds: &herald_core::Inbound::DEFAULT,
    }
}

/// What a follow signed with Ana's key is let through as.
fn followed() -> Verified {
    Verified {
        delivery: Some(encode_hex(
            Parts::new(Framing::BigEndian, "activitypub/delivery/1")
                .part(signing_string(FOLLOW))
                .digest()
                .as_bytes(),
        )),
        signer: Some(ANA.to_owned()),
    }
}

pub(crate) const ACTOR_KEY: &str =
    include_str!("../../../herald-crypto/fixtures/rsa-2048-spki.test.pem");

pub(crate) const ANA: &str = "https://social.example/users/ana";
pub(crate) const ANA_KEY: &str = "https://social.example/users/ana#main-key";
pub(crate) const FOLLOW: &[u8] = br#"{"type":"Follow","actor":"https://social.example/users/ana"}"#;
/// Where the activities here are sent: herald's inbox, on its own host.
const TO: Addressed<'static> = Addressed {
    path: "/inbox",
    audience: "herald.example",
};

pub(crate) fn at() -> Timestamp {
    "2027-01-15T08:00:00Z".parse().unwrap()
}

/// The `Digest` header naming `body`.
fn digest_of(body: &[u8]) -> String {
    format!(
        "SHA-256={}",
        encode_base64(lunarlight_crypto::Digest::of(body).as_bytes())
    )
}

/// The headers of `body` signed with `key_id` by the fake verifier's
/// signature under the actor key, or with `signature` where it is given.
pub(crate) fn activity(
    body: &[u8],
    key_id: &str,
    signature: Option<&str>,
) -> Vec<(String, String)> {
    let digest = digest_of(body);
    let signing = |signature: &str| {
        vec![
            ("Host".to_owned(), "herald.example".to_owned()),
            (
                "Date".to_owned(),
                "Fri, 15 Jan 2027 08:00:00 GMT".to_owned(),
            ),
            ("Digest".to_owned(), digest.clone()),
            (
                "Signature".to_owned(),
                format!(
                    r#"keyId="{key_id}",headers="(request-target) host date digest",signature="{signature}""#
                ),
            ),
        ]
    };
    match signature {
        Some(signature) => signing(signature),
        None => signing(&encode_base64(&signed(body))),
    }
}

/// What a signature of `body`'s activity covers.
fn signing_string(body: &[u8]) -> String {
    format!(
        "(request-target): post /inbox\nhost: herald.example\ndate: Fri, 15 Jan 2027 08:00:00 GMT\ndigest: {}",
        digest_of(body)
    )
}

/// What Ana's key signs `body`'s activity as, as [`FakeMacs`] spells it.
fn signed(body: &[u8]) -> Vec<u8> {
    let message = signing_string(body);
    let public = PublicKey::from_pem(ACTOR_KEY).unwrap().to_pkcs1().unwrap();
    [
        b"RsaPkcs1Sha256|".as_slice(),
        &public,
        b"|",
        message.as_bytes(),
    ]
    .concat()
}

pub(crate) fn borrowed(headers: &[(String, String)]) -> Vec<(&str, &str)> {
    headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

pub(crate) fn document(owner: &str) -> String {
    serde_json::json!({
        "id": ANA,
        "type": "Person",
        "publicKey": { "id": ANA_KEY, "owner": owner, "publicKeyPem": ACTOR_KEY },
    })
    .to_string()
}

/// A scripted answer: the URL's end, its status and its body.
type Answer<'a> = (&'a str, u16, &'a str);

fn checked_activity(
    body: &[u8],
    headers: &[(String, String)],
    answers: &[Answer],
) -> (Result<Verified, Rejected>, Vec<String>) {
    served(body, headers, answers, "application/activity+json")
}

fn served(
    body: &[u8],
    headers: &[(String, String)],
    answers: &[Answer],
    content_type: &str,
) -> (Result<Verified, Rejected>, Vec<String>) {
    kept_by(&MemoryKeyring::new(8), body, headers, answers, content_type)
}

/// How long a key is used before it is read again, in these tests.
const REFRESHED: jiff::SignedDuration = jiff::SignedDuration::from_hours(1);
const REREAD: jiff::SignedDuration = jiff::SignedDuration::from_mins(1);

fn kept_by<K: Keyring>(
    keyring: &K,
    body: &[u8],
    headers: &[(String, String)],
    answers: &[Answer],
    content_type: &str,
) -> (Result<Verified, Rejected>, Vec<String>) {
    let script =
        crate::harness::Script::answering(answers).headed(&[("content-type", content_type)]);
    let keys = Keys {
        keyring,
        refreshed: REFRESHED,
        reread: REREAD,
    };
    let checked = pollster::block_on(activity_verified(
        &FakeVerifier,
        &script,
        &keys,
        TO,
        &borrowed(headers),
        body,
        checking(at()),
    ));
    (checked, script.seen())
}

const JSON: &str = "application/activity+json";

fn known(owner: &str, fetched: Timestamp) -> KnownKey {
    KnownKey {
        owner: owner.to_owned(),
        pem: ACTOR_KEY.to_owned(),
        fetched,
    }
}

#[test]
fn a_key_read_once_checks_the_next_activity_without_reading_it_again() {
    let keyring = MemoryKeyring::new(8);
    let owned = document(ANA);
    let headers = activity(FOLLOW, ANA_KEY, None);
    let (first, seen) = kept_by(
        &keyring,
        FOLLOW,
        &headers,
        &[(ANA, 200, owned.as_str())],
        JSON,
    );
    assert_eq!(first, Ok(followed()));
    assert_eq!(seen, [format!("GET {ANA}")]);
    assert_eq!(
        pollster::block_on(keyring.known(ANA_KEY)).unwrap(),
        Some(known(ANA, at()))
    );
    let (again, seen) = kept_by(&keyring, FOLLOW, &headers, &[], JSON);
    assert_eq!(again.unwrap().signer.as_deref(), Some(ANA));
    assert_eq!(seen, [] as [String; 0]);
}

#[test]
fn a_key_s_document_is_read_no_further_than_the_bounds_let_it() {
    let owned = document(ANA);
    let headers = activity(FOLLOW, ANA_KEY, None);
    let script = crate::harness::Script::answering(&[(ANA, 200, owned.as_str())])
        .headed(&[("content-type", JSON)]);
    let keyring = MemoryKeyring::new(8);
    let keys = Keys {
        keyring: &keyring,
        refreshed: REFRESHED,
        reread: REREAD,
    };
    let bounds = herald_core::Inbound {
        document: owned.len() - 1,
        ..herald_core::Inbound::DEFAULT
    };
    let checked = pollster::block_on(activity_verified(
        &FakeVerifier,
        &script,
        &keys,
        TO,
        &borrowed(&headers),
        FOLLOW,
        Checking {
            now: at(),
            bounds: &bounds,
        },
    ));
    let Err(Rejected::Unfetched { reason }) = checked else {
        panic!("{checked:?}");
    };
    assert_eq!(
        reason,
        format!("the response is larger than {} bytes", owned.len() - 1)
    );
}

#[test]
fn a_key_kept_as_long_as_its_refresh_is_read_again() {
    let keyring = MemoryKeyring::new(8);
    let stale = at().checked_sub(REFRESHED).unwrap();
    pollster::block_on(keyring.know(ANA_KEY, &known(ANA, stale))).unwrap();
    let owned = document(ANA);
    let headers = activity(FOLLOW, ANA_KEY, None);
    let (checked, seen) = kept_by(
        &keyring,
        FOLLOW,
        &headers,
        &[(ANA, 200, owned.as_str())],
        JSON,
    );
    assert_eq!(checked, Ok(followed()));
    assert_eq!(seen, [format!("GET {ANA}")]);
    assert_eq!(
        pollster::block_on(keyring.known(ANA_KEY)).unwrap(),
        Some(known(ANA, at()))
    );
}

#[test]
fn a_key_kept_just_inside_its_refresh_is_used() {
    let keyring = MemoryKeyring::new(8);
    let fresh = at()
        .checked_sub(REFRESHED)
        .unwrap()
        .checked_add(jiff::SignedDuration::from_secs(1))
        .unwrap();
    pollster::block_on(keyring.know(ANA_KEY, &known(ANA, fresh))).unwrap();
    let headers = activity(FOLLOW, ANA_KEY, None);
    let (checked, seen) = kept_by(&keyring, FOLLOW, &headers, &[], JSON);
    assert_eq!(checked, Ok(followed()));
    assert_eq!(seen, [] as [String; 0]);
}

#[test]
fn a_kept_key_the_activity_does_not_hold_under_is_read_again_once_its_reread_has_passed() {
    let keyring = MemoryKeyring::new(8);
    let rotated = "https://social.example/users/bob";
    let read = at().checked_sub(REREAD).unwrap();
    pollster::block_on(keyring.know(ANA_KEY, &known(rotated, read))).unwrap();
    let owned = document(ANA);
    let headers = activity(FOLLOW, ANA_KEY, None);
    let (checked, seen) = kept_by(
        &keyring,
        FOLLOW,
        &headers,
        &[(ANA, 200, owned.as_str())],
        JSON,
    );
    assert_eq!(checked.unwrap().signer.as_deref(), Some(ANA));
    assert_eq!(seen, [format!("GET {ANA}")]);
}

#[test]
fn an_activity_that_does_not_hold_under_a_key_read_within_its_reread_is_refused_unread() {
    let keyring = MemoryKeyring::new(8);
    let rotated = "https://social.example/users/bob";
    let read = at()
        .checked_sub(REREAD)
        .unwrap()
        .checked_add(jiff::SignedDuration::from_secs(1))
        .unwrap();
    pollster::block_on(keyring.know(ANA_KEY, &known(rotated, read))).unwrap();
    let owned = document(ANA);
    let headers = activity(FOLLOW, ANA_KEY, None);
    let (checked, seen) = kept_by(
        &keyring,
        FOLLOW,
        &headers,
        &[(ANA, 200, owned.as_str())],
        JSON,
    );
    assert_eq!(checked, Err(Rejected::Impersonated));
    assert_eq!(seen, [] as [String; 0]);
}

/// A keyring answering each call as it is set to.
pub(crate) struct Answering {
    pub(crate) known: Result<Option<KnownKey>, StoreError>,
    pub(crate) know: Result<(), StoreError>,
    pub(crate) forget: Result<(), StoreError>,
}

impl Keyring for Answering {
    async fn known(&self, _: &str) -> Result<Option<KnownKey>, StoreError> {
        self.known.clone()
    }

    async fn know(&self, _: &str, _: &KnownKey) -> Result<(), StoreError> {
        self.know.clone()
    }

    async fn forget_before(&self, _: Timestamp) -> Result<(), StoreError> {
        self.forget.clone()
    }
}

fn down() -> StoreError {
    StoreError::Unavailable {
        reason: "down".to_owned(),
    }
}

pub(crate) fn keepless() -> Answering {
    let unsupported = || StoreError::Unsupported { what: "keys" };
    Answering {
        known: Err(unsupported()),
        know: Err(unsupported()),
        forget: Err(unsupported()),
    }
}

#[test]
fn a_keyring_keeping_no_keys_reads_every_key_from_its_document() {
    let owned = document(ANA);
    let headers = activity(FOLLOW, ANA_KEY, None);
    let keyring = keepless();
    let (checked, seen) = kept_by(
        &keyring,
        FOLLOW,
        &headers,
        &[(ANA, 200, owned.as_str())],
        JSON,
    );
    assert_eq!(checked, Ok(followed()));
    assert_eq!(seen, [format!("GET {ANA}")]);
    assert_eq!(pollster::block_on(keys_in(&keyring).sweep(at())), Ok(()));
}

#[test]
fn a_keyring_that_cannot_answer_lets_no_activity_through_and_says_why() {
    let owned = document(ANA);
    let headers = activity(FOLLOW, ANA_KEY, None);
    let unread = Answering {
        known: Err(down()),
        ..keepless()
    };
    let (checked, seen) = kept_by(&unread, FOLLOW, &headers, &[], JSON);
    let rejected = Rejected::Unkept {
        reason: down().to_string(),
    };
    assert_eq!(checked, Err(rejected.clone()));
    assert_eq!(seen, [] as [String; 0]);
    assert_eq!(
        rejected.to_string(),
        format!(
            "the keys activities are checked with could not be read or kept, so the activity is not let through: {}",
            down()
        )
    );
    let unkept = Answering {
        know: Err(down()),
        ..keepless()
    };
    let (checked, seen) = kept_by(
        &unkept,
        FOLLOW,
        &headers,
        &[(ANA, 200, owned.as_str())],
        JSON,
    );
    assert_eq!(checked, Err(rejected));
    assert_eq!(seen, [format!("GET {ANA}")]);
    let unswept = Answering {
        forget: Err(down()),
        ..keepless()
    };
    assert_eq!(
        pollster::block_on(keys_in(&unswept).sweep(at())),
        Err(down())
    );
}

#[test]
fn an_activity_is_checked_with_its_actor_s_key_and_names_that_actor() {
    let owned = document(ANA);
    let (checked, seen) = checked_activity(
        FOLLOW,
        &activity(FOLLOW, ANA_KEY, None),
        &[(ANA, 200, owned.as_str())],
    );
    assert_eq!(checked, Ok(followed()));
    assert_eq!(seen, [format!("GET {ANA}")]);
}

#[test]
fn an_activity_whose_actor_is_not_its_signer_is_impersonated() {
    let owned = document(ANA);
    let other = br#"{"type":"Follow","actor":"https://social.example/users/bob"}"#;
    let (checked, _) = checked_activity(
        other,
        &activity(other, ANA_KEY, None),
        &[(ANA, 200, owned.as_str())],
    );
    assert_eq!(checked, Err(Rejected::Impersonated));
    assert_eq!(
        Rejected::Impersonated.to_string(),
        "the activity names an actor other than the owner of the key that signed it, or has its id on another origin"
    );
}

#[test]
fn an_activity_with_a_forged_signature_is_forged_before_its_actor_is_read() {
    let owned = document(ANA);
    let (checked, _) = checked_activity(
        FOLLOW,
        &activity(FOLLOW, ANA_KEY, Some("AAE=")),
        &[(ANA, 200, owned.as_str())],
    );
    assert_eq!(checked, Err(Rejected::Forged));
}

#[test]
fn a_key_that_cannot_be_read_lets_no_activity_through_and_says_why() {
    let owned = document(ANA);
    let elsewhere = document("https://victim.example/users/admin");
    let unkeyed = serde_json::json!({
        "id": ANA,
        "type": "Person",
        "publicKey": { "id": ANA_KEY, "owner": ANA, "publicKeyPem": "not a key" },
    })
    .to_string();
    let cases: [(&str, Vec<Answer>, &str); 4] = [
        (
            ANA_KEY,
            vec![(ANA, 410, "")],
            "the server did not answer with a success (410)",
        ),
        (
            ANA_KEY,
            vec![],
            "https://social.example/users/ana broke off before it answered: no answer is scripted",
        ),
        (
            ANA_KEY,
            vec![(ANA, 200, elsewhere.as_str())],
            "the document is not the one it was fetched as, or names another actor as the key's owner",
        ),
        (
            "http://social.example/users/ana#main-key",
            vec![(ANA, 200, owned.as_str())],
            "the id is not an HTTPS URL naming a host, written as a URL parser writes it",
        ),
    ];
    for (key_id, answers, reason) in cases {
        let (checked, _) =
            checked_activity(FOLLOW, &activity(FOLLOW, key_id, Some("AAE=")), &answers);
        let Err(Rejected::Unfetched { reason: said }) = checked else {
            panic!("{key_id}: {checked:?}");
        };
        assert_eq!(said, reason);
        assert_eq!(
            Rejected::Unfetched {
                reason: said.clone()
            }
            .to_string(),
            format!("the key the activity is signed with could not be read: {said}")
        );
    }
    let (checked, _) = checked_activity(
        FOLLOW,
        &activity(FOLLOW, ANA_KEY, Some("AAE=")),
        &[(ANA, 200, unkeyed.as_str())],
    );
    assert_eq!(checked, Err(Rejected::Unkeyed));
    let (refused, seen) = checked_activity(FOLLOW, &[], &[]);
    assert_eq!(
        refused.unwrap_err().to_string(),
        "the delivery's signature is refused: the request carries no Signature header"
    );
    assert_eq!(seen, Vec::<String>::new());
}

#[test]
fn a_key_served_as_anything_but_activitypub_json_is_not_read() {
    let owned = document(ANA);
    for content_type in ["text/plain", "application/json"] {
        let (checked, _) = served(
            FOLLOW,
            &activity(FOLLOW, ANA_KEY, None),
            &[(ANA, 200, owned.as_str())],
            content_type,
        );
        assert_eq!(
            checked,
            Err(Rejected::Unfetched {
                reason: "the server did not answer the document as ActivityPub JSON".to_owned()
            }),
            "{content_type}"
        );
    }
}

#[test]
fn a_key_s_own_document_is_its_owner_s_only_where_the_owner_lists_it() {
    let alone = "https://social.example/users/ana/main-key";
    let key =
        serde_json::json!({ "id": alone, "owner": ANA, "publicKeyPem": ACTOR_KEY }).to_string();
    let listing = serde_json::json!({ "id": ANA, "type": "Person", "publicKey": { "id": alone, "owner": ANA } })
        .to_string();
    let elsewhere =
        serde_json::json!({ "id": ANA, "type": "Person", "publicKey": { "id": ANA_KEY } })
            .to_string();
    let (checked, seen) = checked_activity(
        FOLLOW,
        &activity(FOLLOW, alone, None),
        &[(alone, 200, key.as_str()), (ANA, 200, listing.as_str())],
    );
    assert_eq!(
        checked.map(|verified| verified.signer),
        Ok(Some(ANA.to_owned()))
    );
    assert_eq!(seen, [format!("GET {alone}"), format!("GET {ANA}")]);
    let (unlisted, _) = checked_activity(
        FOLLOW,
        &activity(FOLLOW, alone, None),
        &[(alone, 200, key.as_str()), (ANA, 200, elsewhere.as_str())],
    );
    assert_eq!(
        unlisted,
        Err(Rejected::Unfetched {
            reason: "the actor the key names as its owner does not list the key".to_owned()
        })
    );
    let (gone, _) = checked_activity(
        FOLLOW,
        &activity(FOLLOW, alone, None),
        &[(alone, 200, key.as_str()), (ANA, 404, "")],
    );
    assert_eq!(
        gone,
        Err(Rejected::Unfetched {
            reason: "the server did not answer with a success (404)".to_owned()
        })
    );
}

#[test]
fn an_activity_whose_own_id_is_on_another_origin_than_its_actor_is_impersonated() {
    let owned = document(ANA);
    let foreign = br#"{"type":"Follow","id":"https://elsewhere.example/f/1","actor":"https://social.example/users/ana"}"#;
    let (checked, _) = checked_activity(
        foreign,
        &activity(foreign, ANA_KEY, None),
        &[(ANA, 200, owned.as_str())],
    );
    assert_eq!(checked, Err(Rejected::Impersonated));
    let homed = br#"{"type":"Follow","id":"https://social.example/f/1","actor":"https://social.example/users/ana"}"#;
    let (checked, _) = checked_activity(
        homed,
        &activity(homed, ANA_KEY, None),
        &[(ANA, 200, owned.as_str())],
    );
    assert_eq!(
        checked.map(|verified| verified.signer),
        Ok(Some(ANA.to_owned()))
    );
    let actorless = br#"{"type":"Follow"}"#;
    let (checked, _) = checked_activity(
        actorless,
        &activity(actorless, ANA_KEY, None),
        &[(ANA, 200, owned.as_str())],
    );
    assert_eq!(
        checked.unwrap_err().to_string(),
        "the document lacks a member that is read"
    );
}

/// Why a follow Ana signed is refused once `changed` has changed its
/// headers.
fn refused(changed: impl Fn(&str, &str) -> String) -> Rejected {
    let headers: Vec<(String, String)> = activity(FOLLOW, ANA_KEY, None)
        .into_iter()
        .map(|(name, value)| {
            let value = changed(&name, &value);
            (name, value)
        })
        .collect();
    let (checked, seen) = checked_activity(FOLLOW, &headers, &[]);
    assert_eq!(seen, [] as [String; 0]);
    checked.unwrap_err()
}

#[test]
fn an_activity_not_signed_as_an_inbox_takes_one_is_refused_before_any_key_is_read() {
    let replacing = |header: &'static str, from: &'static str, to: &'static str| {
        refused(move |name, value| {
            if name == header {
                value.replace(from, to)
            } else {
                value.to_owned()
            }
        })
        .to_string()
    };
    for (header, from, to, said) in [
        (
            "Host",
            "herald.example",
            "victim.example",
            "the delivery was signed for another host",
        ),
        (
            "Signature",
            " date digest",
            " date",
            "the delivery's signature is refused: the signature does not cover digest",
        ),
        (
            "Digest",
            "SHA-256=",
            "SHA-256=AAAA",
            "the delivery's digest does not name its body",
        ),
        (
            "Date",
            "Fri, 15 Jan 2027",
            "one day",
            "the delivery's signature is refused: the date header is not in its form",
        ),
    ] {
        let told = replacing(header, from, to);
        assert!(told.starts_with(said), "{told}");
    }
}

#[test]
fn an_activity_signed_outside_the_window_either_way_is_taken_for_a_replay() {
    let window = herald_core::Inbound::DEFAULT.replay_window;
    for (date, stale) in [
        ("07:54:59", true),
        ("07:55:00", false),
        ("08:05:00", false),
        ("08:05:01", true),
    ] {
        let headers: Vec<(String, String)> = activity(FOLLOW, ANA_KEY, None)
            .into_iter()
            .map(|(name, value)| (name, value.replace("08:00:00", date)))
            .collect();
        let owned = document(ANA);
        let (checked, _) = checked_activity(FOLLOW, &headers, &[(ANA, 200, owned.as_str())]);
        let expected = if stale {
            Rejected::Stale { window }
        } else {
            Rejected::Forged
        };
        assert_eq!(checked, Err(expected), "{date}");
    }
    assert_eq!(
        Rejected::Stale { window }.to_string(),
        "the request was signed more than 5 minutes from now, so it is taken for a replay; check that the sender's clock and herald's are set right"
    );
}

#[test]
fn a_kept_key_that_no_longer_reads_as_one_is_read_again_from_its_document() {
    let owned = document(ANA);
    let headers = activity(FOLLOW, ANA_KEY, None);
    let unreadable = KnownKey {
        pem: "not a key".to_owned(),
        ..known(ANA, at())
    };
    let foreign = known("https://elsewhere.example/users/ana", at());
    for kept in [unreadable, foreign] {
        let keyring = MemoryKeyring::new(8);
        pollster::block_on(keyring.know(ANA_KEY, &kept)).unwrap();
        let (checked, seen) = kept_by(
            &keyring,
            FOLLOW,
            &headers,
            &[(ANA, 200, owned.as_str())],
            JSON,
        );
        assert_eq!(checked, Ok(followed()));
        assert_eq!(seen, [format!("GET {ANA}")]);
        assert_eq!(
            pollster::block_on(keyring.known(ANA_KEY)).unwrap(),
            Some(known(ANA, at()))
        );
    }
}

#[test]
fn an_activity_is_read_as_far_as_its_own_body_whatever_a_document_may_hold() {
    let owned = document(ANA);
    let long = format!(
        r#"{{"type":"Follow","actor":"{ANA}","summary":"{}"}}"#,
        "a".repeat(herald_core::Inbound::DEFAULT.document)
    );
    let (checked, _) = checked_activity(
        long.as_bytes(),
        &activity(long.as_bytes(), ANA_KEY, None),
        &[(ANA, 200, owned.as_str())],
    );
    assert_eq!(checked.unwrap().signer.as_deref(), Some(ANA));
}

#[test]
fn an_activity_with_a_key_written_twice_is_refused_though_its_signature_holds() {
    let owned = document(ANA);
    let twice = br#"{"type":"Follow","actor":"https://social.example/users/bob","actor":"https://social.example/users/ana"}"#;
    let (checked, _) = checked_activity(
        twice,
        &activity(twice, ANA_KEY, None),
        &[(ANA, 200, owned.as_str())],
    );
    assert_eq!(
        checked.unwrap_err().to_string(),
        "the document has an object with a key more than once"
    );
}

/// A verifier under which every signature holds, as more than one of ECDSA's
/// does over the same bytes.
struct Lenient;

impl Verifier for Lenient {
    async fn verify(
        &self,
        algorithm: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> Result<bool, CryptoError> {
        Ok(algorithm == Algorithm::EcdsaP256Sha256)
    }
}

#[test]
fn a_delivery_signed_again_over_the_same_bytes_is_the_same_delivery() {
    let point = [&[0x04][..], &[7; 64]].concat();
    let pem = PublicKey::ec(Curve::P256, &point).unwrap().to_pem();
    let named = |s: u8| {
        let keyring = MemoryKeyring::new(8);
        let kept = KnownKey {
            pem: pem.clone(),
            ..known(ANA, at())
        };
        pollster::block_on(keyring.know(ANA_KEY, &kept)).unwrap();
        let signature = encode_base64(&[0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, s]);
        let headers = activity(FOLLOW, ANA_KEY, Some(&signature));
        pollster::block_on(activity_verified(
            &Lenient,
            &crate::harness::Script::answering(&[]),
            &keys_in(&keyring),
            TO,
            &borrowed(&headers),
            FOLLOW,
            checking(at()),
        ))
    };
    assert_eq!(named(1), Ok(followed()));
    assert_eq!(named(2), Ok(followed()));
}

#[test]
fn a_delivery_sent_again_under_another_id_of_its_key_is_the_same_delivery() {
    let other = "https://social.example/users/ana#key-2";
    let listing = serde_json::json!({
        "id": ANA,
        "type": "Person",
        "publicKey": [
            { "id": ANA_KEY, "owner": ANA, "publicKeyPem": ACTOR_KEY },
            { "id": other, "owner": ANA, "publicKeyPem": ACTOR_KEY },
        ],
    })
    .to_string();
    for key_id in [ANA_KEY, other] {
        let (checked, _) = checked_activity(
            FOLLOW,
            &activity(FOLLOW, key_id, None),
            &[(ANA, 200, listing.as_str())],
        );
        assert_eq!(checked, Ok(followed()), "{key_id}");
    }
}
