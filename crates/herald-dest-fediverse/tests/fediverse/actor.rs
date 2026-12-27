//! What herald reads of other servers' documents and deliveries, and how far.

use herald_core::Inbound;
use herald_dest_fediverse::{inbox, inboxes, rules};
use herald_kinds::Inboxes;
use lunarlight_activitypub::{Found, answered, key};
use lunarlight_http::{Headers, Response};
use serde_json::json;

const KEY: &str = "https://social.example/users/ana#main-key";
const ANA: &str = "https://social.example/users/ana";
const PEM: &str = include_str!("../../../herald-crypto/fixtures/rsa-2048-spki.test.pem");

/// Whether an actor's document naming `context`, or none, holds its key.
fn held(context: Option<&str>) -> Result<bool, &'static str> {
    let mut actor = json!({
        "id": ANA,
        "type": "Person",
        "publicKey": { "id": KEY, "owner": ANA, "publicKeyPem": PEM },
    });
    if let Some(context) = context {
        actor["@context"] = json!(context);
    }
    let body = actor.to_string();
    key(body.as_bytes(), KEY, &rules(body.len()))
        .map(|found| matches!(found, Found::Held(_)))
        .map_err(|error| error.kind())
}

#[test]
fn a_document_that_names_no_context_is_read_as_activity_streams() {
    assert_eq!(held(None), Ok(true));
    assert_eq!(
        held(Some("https://www.w3.org/ns/activitystreams")),
        Ok(true)
    );
    assert_eq!(held(Some("https://w3id.org/security/v1")), Err("context"));
}

#[test]
fn a_document_is_read_no_further_than_its_bound() {
    let body = json!({ "id": ANA, "type": "Person" }).to_string();
    let read = |most| {
        key(body.as_bytes(), KEY, &rules(most))
            .map(drop)
            .map_err(|error| error.kind())
    };
    assert_eq!(read(body.len() - 1), Err("too_large"));
    assert_eq!(read(body.len()), Err("no_key"));
}

#[test]
fn a_document_is_activitypub_json_by_its_content_type() {
    let read = |served: &str| {
        let headers = Headers::received([("Content-Type", served)]);
        answered(&Response::new(200, headers, b"{}".to_vec()), &rules(2)).is_ok()
    };
    for served in [
        "application/activity+json",
        "application/activity+json; charset=utf-8",
        "Application/Activity+JSON",
        "application/activity+json; charset",
        "application/ld+json; profile=\"https://www.w3.org/ns/activitystreams\"",
        "application/ld+json;profile=https://www.w3.org/ns/activitystreams",
    ] {
        assert!(read(served), "{served}");
    }
    for served in [
        "application/json",
        "text/plain",
        "application/ld+json",
        "application/ld+json; profile=\"https://example.org/other\"",
        "text/html; profile=\"https://www.w3.org/ns/activitystreams\"",
    ] {
        assert!(!read(served), "{served}");
    }
}

#[test]
fn an_inbox_is_held_to_the_window_and_the_names_its_bounds_set() {
    let bounds = Inbound {
        replay_window: jiff::SignedDuration::from_mins(7),
        covered: 9,
        ..Inbound::DEFAULT
    };
    let served = inbox("herald.example", &bounds);
    assert_eq!(served.host(), "herald.example");
    assert_eq!(
        served,
        lunarlight_activitypub::Inbox::new("herald.example")
            .within(jiff::SignedDuration::from_mins(7))
            .bounded(lunarlight_signature::cavage::Bounds {
                most: 8192,
                covered: 9,
            })
    );
}

fn delivered(actor: &serde_json::Value) -> Option<Inboxes> {
    inboxes(actor.to_string().as_bytes(), ANA)
}

#[test]
fn a_follower_is_delivered_to_at_its_server_s_shared_inbox_or_else_its_own() {
    let shared = json!({
        "id": ANA,
        "type": "Person",
        "inbox": "https://social.example/users/ana/inbox",
        "endpoints": { "sharedInbox": "https://social.example/inbox" },
    });
    let found = delivered(&shared).unwrap();
    assert_eq!(found.personal, "https://social.example/users/ana/inbox");
    assert_eq!(found.delivered, "https://social.example/inbox");
    let alone =
        json!({ "id": ANA, "type": "Service", "inbox": "https://social.example/users/ana/inbox" });
    let found = delivered(&alone).unwrap();
    assert_eq!(found.delivered, "https://social.example/users/ana/inbox");
}

#[test]
fn a_follower_s_inboxes_are_read_only_from_its_own_document_on_its_own_origin() {
    let foreign =
        json!({ "id": ANA, "type": "Person", "inbox": "https://elsewhere.example/inbox" });
    assert_eq!(delivered(&foreign), None);
    let foreign_shared = json!({
        "id": ANA,
        "type": "Person",
        "inbox": "https://social.example/users/ana/inbox",
        "endpoints": { "sharedInbox": "https://elsewhere.example/inbox" },
    });
    assert_eq!(
        delivered(&foreign_shared).unwrap().delivered,
        "https://social.example/users/ana/inbox"
    );
    let other = json!({ "id": "https://social.example/users/bo", "type": "Person", "inbox": "https://social.example/users/bo/inbox" });
    assert_eq!(delivered(&other), None);
    let note =
        json!({ "id": ANA, "type": "Note", "inbox": "https://social.example/users/ana/inbox" });
    assert_eq!(delivered(&note), None);
    let boxless = json!({ "id": ANA, "type": "Person" });
    assert_eq!(delivered(&boxless), None);
    assert_eq!(inboxes(b"not json", ANA), None);
}
