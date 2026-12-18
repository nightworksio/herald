//! A Postmark and a Resend table, read and checked as the config reads
//! them: each one's keys, its host and the enterprise endpoint in its
//! place, the secret it reads and what doctor says of it.

use herald_dest_email::{
    DestinationOptions, EmailKind, POSTMARK_NOTE, RESEND_NOTE, RouteOptions, Transport,
};
use herald_kinds::{DestinationConfig, DestinationKind, Fault, Placed};
use lunarlight_mail::vendors::{
    MOST_POSTMARK_BYTES as POSTMARK_BYTES, MOST_RESEND_BYTES as RESEND_BYTES,
};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

fn options(transport: &str, extra: &Value) -> DestinationOptions {
    let mut table = json!({
        "transport": transport,
        "from": "herald <releases@example.org>",
    });
    for (key, value) in extra.as_object().unwrap() {
        table[key] = value.clone();
    }
    serde_json::from_value(table).unwrap()
}

fn checked(transport: &str, extra: &Value) -> (DestinationOptions, Vec<Fault>) {
    EmailKind::checked(options(transport, extra), &|_| Err(String::new())).unwrap()
}

fn keys(faults: &[Fault]) -> Vec<String> {
    faults
        .iter()
        .map(|fault| fault.key.clone().unwrap_or_default())
        .collect()
}

fn postmark(extra: &Value) -> (DestinationOptions, Vec<Fault>) {
    let mut table = json!({ "server_token": { "secret": "POSTMARK_SERVER_TOKEN" } });
    for (key, value) in extra.as_object().unwrap() {
        table[key] = value.clone();
    }
    checked("postmark", &table)
}

fn resend(extra: &Value) -> (DestinationOptions, Vec<Fault>) {
    let mut table = json!({ "api_key": { "secret": "RESEND_API_KEY" } });
    for (key, value) in extra.as_object().unwrap() {
        table[key] = value.clone();
    }
    checked("resend", &table)
}

fn named(options: &DestinationOptions) -> Vec<String> {
    options
        .secret_refs()
        .iter()
        .map(|reference| reference.secret.clone())
        .collect()
}

#[test]
fn a_postmark_table_names_its_server_token_and_reaches_postmark_or_its_endpoint() {
    let (options, faults) = postmark(&json!({}));
    assert_eq!(faults, []);
    assert_eq!(options.transport, Transport::Postmark);
    assert_eq!(options.url(), Ok("https://api.postmarkapp.com".to_owned()));
    assert_eq!(
        options
            .credential()
            .map(|reference| reference.secret.as_str()),
        Some("POSTMARK_SERVER_TOKEN")
    );
    assert_eq!(named(&options), ["POSTMARK_SERVER_TOKEN"]);
    assert_eq!(options.reads().len(), 0);
    assert_eq!(options.largest(), POSTMARK_BYTES);
    assert_eq!(Transport::Postmark.most_recipients(), Some(50));
    assert_eq!(options.notes(), [format!("{POSTMARK_NOTE}.")]);
    assert!(Transport::Postmark.utf8().is_err());
    let (proxied, faults) = postmark(&json!({
        "endpoint": "https://postmark.proxy.example.org",
        "message_stream": "broadcast",
    }));
    assert_eq!(faults, []);
    assert_eq!(
        proxied.url(),
        Ok("https://postmark.proxy.example.org".to_owned())
    );
    let placed = Placed::new(
        serde_json::from_value::<RouteOptions>(json!({ "to": "team@example.org" })).unwrap(),
    );
    let token = Secret::named("POSTMARK_SERVER_TOKEN", "p".repeat(36));
    assert!(proxied.reach(&placed, "", token.clone()).is_some());
    let (unreached, _) = postmark(&json!({ "endpoint": "http://postmark.example.org" }));
    assert!(unreached.reach(&placed, "", token).is_none());
}

#[test]
fn a_postmark_table_refuses_a_missing_token_a_stream_it_cannot_name_and_others_keys() {
    let (_, faults) = checked("postmark", &json!({}));
    assert_eq!(
        faults,
        [Fault::at(
            "server_token",
            "Postmark takes each message with a server token; give the secret holding it, such as { secret = \"POSTMARK_SERVER_TOKEN\" }"
        )]
    );
    for stream in ["", "a b", "é", &"s".repeat(257)] {
        assert_eq!(
            postmark(&json!({ "message_stream": stream })).1,
            [Fault::at(
                "message_stream",
                "it is not a message stream's id; give one, such as \"outbound\""
            )],
            "{stream:?}"
        );
    }
    assert_eq!(
        postmark(&json!({ "message_stream": "s".repeat(256) })).1,
        []
    );
    assert_eq!(
        postmark(&json!({ "endpoint": "http://example.org" })).1,
        [Fault::at(
            "endpoint",
            "it is not an https URL of a host alone; give one, such as \"https://api.postmarkapp.com\""
        )]
    );
    assert_eq!(
        keys(
            &postmark(
                &json!({ "api_key": { "secret": "K" }, "region": "eu", "domain": "mg.example.org" })
            )
            .1
        ),
        ["region", "domain", "api_key"]
    );
    let (_, foreign) = checked(
        "resend",
        &json!({
            "api_key": { "secret": "RESEND_API_KEY" },
            "server_token": { "secret": "POSTMARK_SERVER_TOKEN" },
            "message_stream": "outbound",
        }),
    );
    assert_eq!(keys(&foreign), ["server_token", "message_stream"]);
    assert_eq!(
        foreign[0],
        Fault::at(
            "server_token",
            "Resend takes no server_token, a key of Postmark alone; drop it"
        )
    );
}

#[test]
fn a_resend_table_names_its_api_key_and_reaches_resend_or_its_endpoint() {
    let (options, faults) = resend(&json!({}));
    assert_eq!(faults, []);
    assert_eq!(options.url(), Ok("https://api.resend.com".to_owned()));
    assert_eq!(
        options
            .credential()
            .map(|reference| reference.secret.as_str()),
        Some("RESEND_API_KEY")
    );
    assert_eq!(named(&options), ["RESEND_API_KEY"]);
    assert_eq!(options.reads().len(), 0);
    assert_eq!(options.largest(), RESEND_BYTES);
    assert_eq!(Transport::Resend.most_recipients(), Some(50));
    assert_eq!(options.notes(), [format!("{RESEND_NOTE}.")]);
    assert!(Transport::Resend.utf8().is_err());
    let (proxied, _) = resend(&json!({ "endpoint": "https://resend.proxy.example.org" }));
    assert_eq!(
        proxied.url(),
        Ok("https://resend.proxy.example.org".to_owned())
    );
    let placed = Placed::new(
        serde_json::from_value::<RouteOptions>(json!({ "to": "team@example.org" })).unwrap(),
    );
    assert!(
        proxied
            .reach(&placed, "", Secret::named("RESEND_API_KEY", "r".repeat(36)))
            .is_some()
    );
    let (_, missing) = checked("resend", &json!({}));
    assert_eq!(
        missing,
        [Fault::at(
            "api_key",
            "Resend takes each message with an API key; give the secret holding it, such as { secret = \"RESEND_API_KEY\" }"
        )]
    );
    assert_eq!(
        keys(
            &checked(
                "ses",
                &json!({ "region": "eu-west-1", "server_token": { "secret": "T" } })
            )
            .1
        ),
        ["server_token"]
    );
}
