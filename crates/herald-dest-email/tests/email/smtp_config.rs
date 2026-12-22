//! An email table sending by SMTP, read and checked as the config reads
//! it: its server, how a session is secured, how herald signs in.

use herald_dest_email::{DestinationOptions, EmailKind, SEND_AS_APP_NOTE, Transport};
use herald_kinds::{DestinationConfig, DestinationKind, Fault};
use herald_ports::Opening;

use crate::common::dial;
use serde_json::{Value, json};

fn options(extra: &Value) -> DestinationOptions {
    let mut table = json!({
        "transport": "smtp",
        "from": "herald <releases@example.org>",
        "host": "smtp.example.org",
        "username": "herald",
        "password": { "secret": "SMTP_PASSWORD" },
    });
    for (key, value) in extra.as_object().unwrap() {
        if value.is_null() {
            table.as_object_mut().unwrap().remove(key);
        } else {
            table[key] = value.clone();
        }
    }
    serde_json::from_value(table).unwrap()
}

fn faults(extra: &Value) -> Vec<(Option<String>, String)> {
    EmailKind::checked(options(extra), &|_| Err(String::new()))
        .unwrap()
        .1
        .into_iter()
        .map(|Fault { key, message }| (key, message))
        .collect()
}

fn keys(extra: &Value) -> Vec<String> {
    faults(extra)
        .into_iter()
        .filter_map(|(key, _)| key)
        .collect()
}

#[test]
fn a_server_is_reached_over_tls_on_465_where_nothing_else_is_said() {
    let options = options(&json!({}));
    assert_eq!(options.transport, Transport::Smtp);
    assert_eq!(faults(&json!({})), []);
    assert_eq!(options.smtp_opening(), Opening::Tls);
    assert_eq!(
        options.streams_to(),
        Some(dial("smtp.example.org", 465, Opening::Tls))
    );
    assert_eq!(
        options.credential().map(|secret| secret.secret.as_str()),
        Some("SMTP_PASSWORD")
    );
    let starttls = self::options(&json!({ "tls": "starttls" }));
    assert_eq!(starttls.smtp_opening(), Opening::StartTls);
    assert_eq!(
        starttls.streams_to(),
        Some(dial("smtp.example.org", 587, Opening::StartTls))
    );
    let ported = self::options(&json!({ "tls": "starttls", "port": 2587 }));
    assert_eq!(
        ported.streams_to(),
        Some(dial("smtp.example.org", 2587, Opening::StartTls))
    );
}

#[test]
fn a_host_that_ends_in_a_number_is_no_name_and_is_dialled_by_none() {
    for host in ["mail.123", "10.1", "mail.0x7f"] {
        let numbered = json!({ "host": host });
        assert_eq!(keys(&numbered), ["host"], "{host}");
        assert_eq!(options(&numbered).streams_to(), None, "{host}");
    }
}

#[test]
fn a_plain_session_is_taken_to_a_loopback_host_alone() {
    assert_eq!(
        faults(&json!({ "tls": "none" })),
        [(
            Some("tls".to_owned()),
            "a plain session is taken to a loopback host alone, such as a local test server; set tls to \"implicit\" or \"starttls\"".to_owned()
        )]
    );
    for host in ["127.0.0.1", "localhost", "::1"] {
        let local = json!({ "tls": "none", "host": host });
        assert_eq!(faults(&local), [], "{host}");
        assert_eq!(
            options(&local).streams_to(),
            Some(dial(host, 25, Opening::Plain))
        );
    }
}

#[test]
fn a_host_port_and_greeting_name_are_written_as_they_must_be() {
    assert_eq!(keys(&json!({ "host": null })), ["host"]);
    for host in [
        "smtp example.org",
        "smtp.example.org\r\nRCPT TO:<x@example.org>",
        "-a.example.org",
    ] {
        assert_eq!(keys(&json!({ "host": host })), ["host"], "{host}");
    }
    assert_eq!(keys(&json!({ "host": "192.0.2.25" })), [] as [String; 0]);
    assert_eq!(keys(&json!({ "port": 0 })), ["port"]);
    assert_eq!(
        keys(&json!({ "hello": "herald.example.org" })),
        [] as [String; 0]
    );
    assert_eq!(
        keys(&json!({ "hello": "herald.example.org\r\nMAIL FROM:<x@example.org>" })),
        ["hello"]
    );
    assert_eq!(keys(&json!({ "hello": "192.0.2.25" })), ["hello"]);
}

#[test]
fn a_password_signs_in_as_a_user_alone_and_takes_no_key_of_a_token() {
    assert_eq!(
        keys(&json!({ "username": null, "password": null })),
        ["username", "password"]
    );
    assert_eq!(keys(&json!({ "username": "her\u{1}ald" })), ["username"]);
    assert_eq!(keys(&json!({ "username": "a".repeat(256) })), ["username"]);
    assert_eq!(keys(&json!({ "auth": "login" })), [] as [String; 0]);
    assert_eq!(
        keys(&json!({ "oauth": "microsoft", "tenant": "contoso.onmicrosoft.com" })),
        ["oauth", "tenant"]
    );
}

#[test]
fn xoauth2_from_microsoft_signs_in_as_an_app_for_exchange_online_in_its_cloud() {
    let app = json!({
        "auth": "xoauth2",
        "oauth": "microsoft",
        "username": null,
        "password": null,
        "tenant": "contoso.onmicrosoft.com",
        "client_id": "app",
        "client_secret": { "secret": "SMTP_CLIENT_SECRET" },
    });
    assert_eq!(faults(&app), []);
    let options = options(&app);
    assert_eq!(
        options.credential().map(|secret| secret.secret.as_str()),
        Some("SMTP_CLIENT_SECRET")
    );
    assert_eq!(options.notes(), [format!("{SEND_AS_APP_NOTE}.")]);
    assert_eq!(options.reads(), [] as [&herald_core::SecretRef; 0]);
    assert_eq!(
        options.url(),
        Ok("https://login.microsoftonline.com".to_owned())
    );
    assert_eq!(self::options(&json!({})).url(), Ok(String::new()));
    let mut passworded = app.clone();
    passworded["auth"] = json!("plain");
    assert_eq!(self::options(&passworded).notes(), [] as [String; 0]);
    let mut elsewhere = app.clone();
    elsewhere["transport"] = json!("graph");
    assert!(
        self::options(&elsewhere)
            .notes()
            .iter()
            .all(|note| !note.starts_with(SEND_AS_APP_NOTE))
    );
    let mut sovereign = app.clone();
    sovereign["cloud"] = json!("gcc-high");
    assert_eq!(keys(&sovereign), ["resource"]);
    sovereign["resource"] = json!("https://outlook.office365.us");
    assert_eq!(faults(&sovereign), []);
    sovereign["resource"] = json!("outlook.office365.us");
    assert_eq!(keys(&sovereign), ["resource"]);
    let mut mixed = app.clone();
    mixed["password"] = json!({ "secret": "SMTP_PASSWORD" });
    mixed["refresh_token"] = json!({ "secret": "SMTP_REFRESH_TOKEN" });
    assert_eq!(keys(&mixed), ["password", "refresh_token"]);
    let mut unnamed = app;
    unnamed.as_object_mut().unwrap().remove("oauth");
    assert_eq!(keys(&unnamed), ["oauth"]);
}

#[test]
fn xoauth2_from_google_signs_in_with_a_refresh_token_or_a_service_account() {
    let refreshing = json!({
        "auth": "xoauth2",
        "oauth": "google",
        "username": null,
        "password": null,
        "client_id": "client",
        "client_secret": { "secret": "GOOGLE_CLIENT_SECRET" },
        "refresh_token": { "secret": "GOOGLE_REFRESH_TOKEN" },
    });
    assert_eq!(faults(&refreshing), []);
    let options = options(&refreshing);
    assert_eq!(
        options.credential().map(|secret| secret.secret.as_str()),
        Some("GOOGLE_REFRESH_TOKEN")
    );
    assert_eq!(
        options
            .reads()
            .iter()
            .map(|secret| secret.secret.as_str())
            .collect::<Vec<_>>(),
        ["GOOGLE_CLIENT_SECRET"]
    );
    assert_eq!(
        options.url(),
        Ok("https://oauth2.googleapis.com/token".to_owned())
    );
    let delegated = json!({
        "auth": "xoauth2",
        "oauth": "google",
        "username": "releases@example.org",
        "password": null,
        "service_account": "herald@project.iam.gserviceaccount.com",
        "private_key": { "secret": "GOOGLE_PRIVATE_KEY" },
    });
    assert_eq!(faults(&delegated), []);
    assert!(
        self::options(&delegated).notes()[0].ends_with("https://mail.google.com/ alone."),
        "{:?}",
        self::options(&delegated).notes()
    );
    let mut tenanted = delegated.clone();
    tenanted["tenant"] = json!("contoso.onmicrosoft.com");
    assert_eq!(keys(&tenanted), ["tenant"]);
    let mut misnamed = delegated;
    misnamed["username"] = json!("not an address");
    assert_eq!(keys(&misnamed), ["username"]);
}

#[test]
fn a_key_of_smtp_is_refused_on_any_other_transport_and_no_url_is_reached_with_a_password() {
    let ses =
        json!({ "transport": "ses", "region": "eu-west-1", "username": null, "password": null });
    assert_eq!(keys(&ses), ["host"]);
    assert_eq!(options(&json!({})).url(), Ok(String::new()));
    let microsoft = options(&json!({
        "auth": "xoauth2",
        "oauth": "microsoft",
        "password": null,
        "tenant": "contoso.onmicrosoft.com",
        "client_id": "app",
        "client_secret": { "secret": "SMTP_CLIENT_SECRET" },
    }));
    assert_eq!(
        microsoft.url(),
        Ok("https://login.microsoftonline.com".to_owned())
    );
}
