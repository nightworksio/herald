use std::sync::Mutex;

use herald_core::{Entry, Sent, Step, public_pem};
use herald_crypto::{RingSigner, RingVerifier, SystemRandom};
use herald_dest_fediverse::{ActivityPub, ActorRouteOptions};
use herald_ports::{public_half, signature, verified};
use herald_testing::{FakeClock, sample};
use lunarlight_activitypub::{Delivery, Owned};
use lunarlight_crypto::{Algorithm, PublicKey};
use lunarlight_http::{Headers, Http, HttpError, Request, Response};
use lunarlight_secret::Secret;

use crate::*;

const RSA: &str = include_str!("../../../herald-crypto/fixtures/rsa-2048-pkcs8.test.hex");
const ROTATED: &str =
    include_str!("../../../herald-crypto/fixtures/rsa-2048-pkcs8-rotated.test.hex");

#[derive(Default)]
struct Kept(Mutex<Option<Request>>);

impl Http for Kept {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        *self.0.lock().unwrap() = Some(request);
        Ok(Response::new(202, Headers::new(), Vec::new()))
    }
}

pub(super) fn pkcs8() -> String {
    armoured(RSA)
}

fn armoured(hex: &str) -> String {
    use lunarlight_crypto::encode_base64;
    let hex = hex.trim();
    let der: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
        .collect();
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        encode_base64(&der)
    )
}

#[test]
fn a_delivery_herald_signs_is_one_its_own_inbox_takes_under_the_key_its_actor_publishes() {
    let secret = Secret::named("HERALD_ACTIVITYPUB_KEY", pkcs8());
    let actor = ActivityPub::new(
        "herald.example",
        "",
        secret.clone(),
        ActorRouteOptions {
            actor: "php-mutation-gate".to_owned(),
            content_warning: None,
            visibility: herald_dest_fediverse::Audience::Public,
            language: None,
        },
    );
    let now: jiff::Timestamp = "2026-11-03T08:00:00Z".parse().unwrap();
    let announcement = sample::announcement();
    let kept = Kept::default();
    let sent = pollster::block_on(actor.send(
        &kept,
        &RingSigner::new(SystemRandom),
        now,
        &Step::Deliver("https://social.example:8443/inbox".to_owned()),
        &announcement,
        &Entry::new(announcement.key),
    ))
    .unwrap();
    assert!(matches!(sent, Sent::Landed(_)), "{sent:?}");
    let request = kept.0.lock().unwrap().take().unwrap();
    let headers: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().to_string()))
        .chain([("Host".to_owned(), "social.example:8443".to_owned())])
        .collect();
    let headers = Headers::received(
        headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    );
    let published = pollster::block_on(public_half(
        &RingSigner::new(SystemRandom),
        Algorithm::RsaPkcs1Sha256,
        &secret,
    ))
    .unwrap();
    let key_id = "https://herald.example/users/php-mutation-gate#main-key";
    let rules = herald_dest_fediverse::rules(request.body.len());
    let owned = Owned::kept(
        key_id,
        "https://herald.example/users/php-mutation-gate",
        PublicKey::from_pem(&public_pem(&published)).unwrap(),
        &rules,
    )
    .unwrap();
    let inbox = herald_dest_fediverse::inbox("social.example:8443", &herald_core::Inbound::DEFAULT);
    let taken = |body: &[u8]| {
        let delivery = Delivery {
            method: "POST",
            path: "/inbox",
            headers: &headers,
            body,
        };
        let signed = inbox.check(delivery, &FakeClock::at(now))?;
        pollster::block_on(signed.verify(&RingVerifier::verifying(), &owned, &rules))
    };
    assert_eq!(
        taken(&request.body).unwrap().actor(),
        "https://herald.example/users/php-mutation-gate"
    );
    assert_eq!(
        taken(b"{\"type\":\"Undo\"}").unwrap_err().kind(),
        "digest_mismatch"
    );
}

#[test]
fn a_public_base_connects_to_any_public_address_and_another_to_its_origin_alone() {
    assert!(
        native(
            herald_ports::Base::Public,
            &herald_ports::Outbound::default()
        )
        .is_ok()
    );
    assert!(
        native(
            herald_ports::Base::At("https://discord.com/api/v10"),
            &herald_ports::Outbound::default()
        )
        .is_ok()
    );
    assert!(
        native(
            herald_ports::Base::At("http://discord.com"),
            &herald_ports::Outbound::default()
        )
        .is_err()
    );
    let among = |bases: [&str; 2]| bases.map(ToOwned::to_owned);
    assert!(
        native(
            herald_ports::Base::Among(&among([
                "https://repo.packagist.org",
                "https://packagist.org"
            ])),
            &herald_ports::Outbound::default()
        )
        .is_ok()
    );
    assert!(
        native(
            herald_ports::Base::Among(&among([
                "https://repo.packagist.org",
                "http://packagist.org"
            ])),
            &herald_ports::Outbound::default()
        )
        .is_err()
    );
    assert!(
        native(
            herald_ports::Base::At("waiting+http://127.0.0.1:9001"),
            &herald_ports::Outbound::default()
        )
        .is_err()
    );
    assert!(waiting("http://127.0.0.1:9001", &herald_ports::Outbound::default()).is_ok());
    assert!(waiting("http://discord.com", &herald_ports::Outbound::default()).is_err());
}

fn followed(key: Option<String>) -> super::world::Setup {
    let mut setup = super::world::setup(&format!(
        "{}{}",
        super::world::CONFIG,
        r#"[destinations.fedi]
kind = "activitypub"
domain = "herald.example"
key = { secret = "HERALD_ACTIVITYPUB_KEY" }
[[routes]]
id = "followed"
sources = ["cli"]
destination = "fedi"
template = "release"
actor = "cli"
"#
    ));
    if let Some(key) = key {
        setup.vars.insert("HERALD_ACTIVITYPUB_KEY".to_owned(), key);
    }
    setup
}

const UNKEYED: &str = "the destination \"fedi\" signs with HERALD_ACTIVITYPUB_KEY, which is not an RSA private key of 2048 to 8192 bits in a PKCS#8 PEM";

#[test]
fn doctor_loads_the_actor_s_key_where_it_is_set() {
    let world = super::world::World::default();
    let served = ["doctor", "--layer", "server"];
    let keyed = super::world::herald(&followed(Some(pkcs8())), &world, &served);
    assert_eq!(keyed.code, DONE, "{}", keyed.out);
    assert!(
        !keyed.out.contains("HERALD_ACTIVITYPUB_KEY"),
        "{}",
        keyed.out
    );
    let unset = super::world::herald(&followed(None), &world, &served);
    assert_eq!(unset.code, DONE, "{}", unset.out);
    assert!(
        unset
            .out
            .lines()
            .any(|line| line.starts_with("Nothing that reads ")
                && line.contains("HERALD_ACTIVITYPUB_KEY")),
        "{}",
        unset.out
    );
    let public = public_pem(
        &pollster::block_on(public_half(
            &herald_crypto::RingSigner::new(SystemRandom),
            Algorithm::RsaPkcs1Sha256,
            &Secret::named("HERALD_ACTIVITYPUB_KEY", pkcs8()),
        ))
        .unwrap(),
    );
    for bad in ["not a key".to_owned(), public] {
        let mistaken = super::world::herald(&followed(Some(bad)), &world, &served);
        assert_eq!(mistaken.code, MISTAKEN, "{}", mistaken.out);
        assert!(mistaken.out.contains(UNKEYED), "{}", mistaken.out);
    }
}

#[test]
fn a_run_whose_actor_key_cannot_sign_sends_nothing() {
    let world = super::world::World::default();
    let ran = super::world::herald(
        &followed(Some("not a key".to_owned())),
        &world,
        &super::world::ANNOUNCE,
    );
    assert_eq!(ran.code, STOPPED, "{}", ran.out);
    assert!(ran.err.contains(UNKEYED), "{}", ran.err);
}

#[test]
fn each_composition_signs_with_the_key_its_config_names_when_it_is_composed() {
    use herald_compose::Host as _;
    use lunarlight_secret::Secrets as _;

    let connector = Connector::new(&|_, _| Err(String::new()), &|_, _| Err(String::new()));
    let composed = |hex: &str| {
        let vars = BTreeMap::from([("HERALD_ACTIVITYPUB_KEY".to_owned(), armoured(hex))]);
        let native = crate::stores::Native::new(&vars, &connector);
        let key = pollster::block_on(native.secrets().get("HERALD_ACTIVITYPUB_KEY")).unwrap();
        let signer = native.signer();
        let signature =
            pollster::block_on(signature(signer, Algorithm::RsaPkcs1Sha256, &key, b"note"));
        let public = pollster::block_on(public_half(signer, Algorithm::RsaPkcs1Sha256, &key));
        (signature.unwrap(), public.unwrap())
    };
    let (_, before) = composed(RSA);
    let (signature, after) = composed(ROTATED);
    assert_ne!(before, after);
    let holds = |published: &[u8]| {
        let key = PublicKey::from_pem(&public_pem(published))
            .unwrap()
            .to_pkcs1()
            .unwrap();
        pollster::block_on(verified(
            &RingVerifier::verifying(),
            Algorithm::RsaPkcs1Sha256,
            &key,
            b"note",
            &signature,
        ))
    };
    assert!(holds(&after));
    assert!(!holds(&before));
}
