use herald_crypto::{RingSigner, SystemRandom};
use herald_ports::signature;
use lunarlight_crypto::Algorithm;
use lunarlight_secret::Secret;
use serde_json::json;

use super::world::*;

pub(super) const PUBLIC: &str = "/channels/1566200000000000100/messages";
pub(super) const PRIVATE: &str = "/channels/1566200000000000200/messages";
pub(super) const SECRET: &str = "Phoenix";

pub(super) fn sent(world: &World, channel: &str) -> usize {
    let seen = world.state.lock().unwrap().seen.clone();
    seen.iter().filter(|line| line.ends_with(channel)).count()
}

pub(super) fn private_only(world: &World, run: &Run) {
    assert_eq!(sent(world, PRIVATE), 1, "{}{}", run.out, run.err);
    assert_eq!(sent(world, PUBLIC), 0, "{}", run.out);
    assert!(!run.out.contains(SECRET), "{}", run.out);
    assert!(!run.err.contains(SECRET), "{}", run.err);
}

pub(super) fn lambda(world: &World, config: &str, (event, payload): (&str, &str)) -> Run {
    let mut setup = setup(config);
    for (name, value) in [
        ("AWS_LAMBDA_RUNTIME_API", "127.0.0.1:9001"),
        ("HERALD_WEBHOOK", "hook-secret"),
    ] {
        setup.vars.insert(name.to_owned(), value.to_owned());
    }
    let signature = on_tokio(signature(
        &RingSigner::new(SystemRandom),
        Algorithm::HmacSha256,
        &Secret::named("HERALD_WEBHOOK", "hook-secret"),
        payload.as_bytes(),
    ))
    .unwrap();
    world.state.lock().unwrap().invocations.push_back(json!({
        "version": "2.0",
        "requestContext": { "http": { "method": "POST" } },
        "rawPath": "/hooks/cli",
        "rawQueryString": "",
        "headers": {
            "x-hub-signature-256": format!("sha256={}", lunarlight_crypto::encode_hex(&signature)),
            "x-github-event": event,
            "x-github-delivery": "d-1",
        },
        "body": payload,
        "isBase64Encoded": false,
    }));
    herald(&setup, world, &["lambda"])
}

pub(super) fn setup_with(config: &str, event: &str) -> Setup {
    let mut setup = setup(config);
    setup
        .vars
        .insert("GITHUB_EVENT_NAME".to_owned(), event.to_owned());
    setup
}
