//! An email table through Gmail or Microsoft Graph, and every table's blind
//! copies, `separately` and addresses beyond ASCII, read and checked as the
//! config reads them: each key a transport takes and refuses, the secrets
//! it reads, how a route's messages are copied, and what doctor says of it.

use base64::Engine as _;
use herald_dest_email::{
    Carrier, DELEGATED_NOTE, DestinationOptions, Email, EmailKind, FEWEST_BYTES, GMAIL_BYTES,
    GRAPH_BYTES, GRAPH_MOST, GRAPH_NOTE, HEADER_NOTE, MOST_BYTES, RouteOptions, Transport,
};
use herald_kinds::{DestinationConfig, DestinationKind, Fault, Placed, Placing};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

fn table(base: Value, extra: &Value) -> DestinationOptions {
    let mut table = base;
    for (key, value) in extra.as_object().unwrap() {
        table[key] = value.clone();
    }
    serde_json::from_value(table).unwrap()
}

fn gmail(extra: &Value) -> DestinationOptions {
    table(
        json!({
            "transport": "gmail",
            "from": "herald <releases@example.org>",
            "client_id": "client.apps.googleusercontent.com",
            "client_secret": { "secret": "GMAIL_CLIENT_SECRET" },
            "refresh_token": { "secret": "GMAIL_REFRESH_TOKEN" },
        }),
        extra,
    )
}

fn delegated(extra: &Value) -> DestinationOptions {
    table(
        json!({
            "transport": "gmail",
            "from": "herald <releases@example.org>",
            "service_account": "herald@project.iam.gserviceaccount.com",
            "private_key": { "secret": "GMAIL_PRIVATE_KEY" },
        }),
        extra,
    )
}

fn graph(extra: &Value) -> DestinationOptions {
    table(
        json!({
            "transport": "graph",
            "from": "herald <releases@contoso.com>",
            "tenant": "contoso.onmicrosoft.com",
            "client_id": "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9",
            "client_secret": { "secret": "GRAPH_CLIENT_SECRET" },
        }),
        extra,
    )
}

fn mailgun(extra: &Value) -> DestinationOptions {
    table(
        json!({
            "transport": "mailgun",
            "from": "herald <releases@mg.example.org>",
            "region": "eu",
            "domain": "mg.example.org",
            "api_key": { "secret": "MAILGUN_API_KEY" },
        }),
        extra,
    )
}

fn faults(options: DestinationOptions) -> Vec<Fault> {
    EmailKind::checked(options, &|_| Err(String::new()))
        .unwrap()
        .1
}

fn keyed(options: DestinationOptions) -> Vec<(Option<String>, String)> {
    faults(options)
        .into_iter()
        .map(|fault| (fault.key, fault.message))
        .collect()
}

fn keys(options: DestinationOptions) -> Vec<String> {
    faults(options)
        .into_iter()
        .map(|fault| fault.key.unwrap_or_default())
        .collect()
}

fn route(written: &Value) -> RouteOptions {
    serde_json::from_value(written.clone()).unwrap()
}

fn placed(options: &DestinationOptions, written: &Value) -> Vec<Fault> {
    EmailKind::placed(
        options,
        &route(written),
        Placing {
            destination: "mail",
            subscribers: false,
        },
    )
}

fn secret(name: &str) -> Secret<String> {
    Secret::named(name, ["va", "lue"].concat())
}

fn names(references: &[&herald_core::SecretRef]) -> Vec<String> {
    references
        .iter()
        .map(|reference| reference.secret.clone())
        .collect()
}

fn reached(
    options: &DestinationOptions,
    written: &Value,
    read: Vec<Secret<String>>,
) -> Option<Email> {
    reached_with(secret("CREDENTIAL"), options, written, read)
}

fn reached_with(
    credential: Secret<String>,
    options: &DestinationOptions,
    written: &Value,
    read: Vec<Secret<String>>,
) -> Option<Email> {
    let reached = options.reach_reading(&Placed::new(route(written)), "", (credential, read))?;
    reached.of::<Email>().cloned()
}

const EVERY: &str =
    r#"{ "to": "team@example.org", "cc": "lead@example.org", "bcc": "hidden@example.org" }"#;

fn every() -> Value {
    serde_json::from_str(EVERY).unwrap()
}

#[test]
fn a_gmail_table_signs_in_with_a_refresh_token_and_reads_its_client_s_secret_beside_it() {
    let options = gmail(&json!({}));
    assert_eq!(faults(options.clone()), []);
    assert_eq!(options.url(), Ok("https://gmail.googleapis.com".to_owned()));
    assert_eq!(
        options
            .credential()
            .map(|reference| reference.secret.as_str()),
        Some("GMAIL_REFRESH_TOKEN")
    );
    assert_eq!(names(&options.reads()), ["GMAIL_CLIENT_SECRET"]);
    assert_eq!(
        names(&options.secret_refs()),
        ["GMAIL_CLIENT_SECRET", "GMAIL_REFRESH_TOKEN"]
    );
    let public = gmail(&json!({ "client_secret": null }));
    assert_eq!(faults(public.clone()), []);
    assert_eq!(public.reads().len(), 0);
    let email = reached(&options, &json!({ "to": "team@example.org" }), Vec::new()).unwrap();
    assert!(matches!(email.carrier(), Carrier::Gmail(_)));
    assert!(
        reached(
            &gmail(&json!({ "client_id": null })),
            &json!({ "to": "a@example.org" }),
            Vec::new()
        )
        .is_none()
    );
    assert_eq!(options.notes(), Vec::<String>::new());
}

#[test]
fn a_gmail_table_signs_in_as_a_service_account_for_its_user_with_its_key_alone() {
    let options = delegated(&json!({}));
    assert_eq!(faults(options.clone()), []);
    assert_eq!(
        options
            .credential()
            .map(|reference| reference.secret.as_str()),
        Some("GMAIL_PRIVATE_KEY")
    );
    assert_eq!(options.reads().len(), 0);
    assert_eq!(
        options.notes(),
        [format!(
            "{DELEGATED_NOTE} https://www.googleapis.com/auth/gmail.send alone."
        )]
    );
    assert_eq!(
        faults(delegated(&json!({ "user": "other@example.org" }))),
        []
    );
    let email = reached(&options, &json!({ "to": "team@example.org" }), Vec::new()).unwrap();
    assert!(matches!(email.carrier(), Carrier::Gmail(_)));
}

#[test]
fn a_gmail_table_takes_one_way_to_sign_in_whole() {
    let both = gmail(&json!({
        "service_account": "herald@project.iam.gserviceaccount.com",
        "private_key": { "secret": "K" },
    }));
    assert!(keys(both).contains(&"refresh_token".to_owned()));
    let neither = gmail(&json!({ "refresh_token": null }));
    let said = keyed(neither);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0.as_deref(), Some("refresh_token"));
    assert!(
        said[0].1.contains("service_account with private_key"),
        "{said:?}"
    );
    assert_eq!(keys(gmail(&json!({ "client_id": null }))), ["client_id"]);
    assert_eq!(keys(gmail(&json!({ "user": "a@example.org" }))), ["user"]);
    assert_eq!(
        keys(delegated(&json!({
            "client_id": "c",
            "client_secret": { "secret": "S" },
        }))),
        ["client_id", "client_secret"]
    );
    assert_eq!(
        keys(delegated(&json!({ "service_account": null }))),
        ["service_account"]
    );
    assert_eq!(
        keys(delegated(&json!({ "private_key": null }))),
        ["private_key"]
    );
    assert_eq!(
        keys(delegated(&json!({ "service_account": "not an address" }))),
        ["service_account"]
    );
    assert_eq!(
        keys(delegated(&json!({ "user": "not an address" }))),
        ["user"]
    );
    assert_eq!(
        keys(gmail(&json!({ "max_bytes": GMAIL_BYTES + 1 }))),
        ["max_bytes"]
    );
    assert_eq!(faults(gmail(&json!({ "max_bytes": GMAIL_BYTES }))), []);
}

#[test]
fn a_graph_table_signs_in_as_an_app_of_its_tenant_in_its_cloud() {
    let options = graph(&json!({}));
    assert_eq!(faults(options.clone()), []);
    assert_eq!(options.url(), Ok("https://graph.microsoft.com".to_owned()));
    for (cloud, host) in [
        ("public", "https://graph.microsoft.com"),
        ("gcc-high", "https://graph.microsoft.us"),
        ("dod", "https://dod-graph.microsoft.us"),
        ("china", "https://microsoftgraph.chinacloudapi.cn"),
    ] {
        assert_eq!(graph(&json!({ "cloud": cloud })).url(), Ok(host.to_owned()));
    }
    assert_eq!(
        options
            .credential()
            .map(|reference| reference.secret.as_str()),
        Some("GRAPH_CLIENT_SECRET")
    );
    assert_eq!(options.reads().len(), 0);
    assert_eq!(options.notes(), [format!("{GRAPH_NOTE}.")]);
    let email = reached(&options, &json!({ "to": "team@example.org" }), Vec::new()).unwrap();
    assert!(matches!(email.carrier(), Carrier::Graph(_)));
    for missing in ["tenant", "client_id"] {
        assert!(
            reached(
                &graph(&json!({ missing: null })),
                &json!({ "to": "a@example.org" }),
                Vec::new()
            )
            .is_none()
        );
    }
    assert_eq!(keys(graph(&json!({ "tenant": null }))), ["tenant"]);
    assert_eq!(
        keys(graph(&json!({ "tenant": "not a tenant" }))),
        ["tenant"]
    );
    let long = format!("{}a", "a.".repeat(126));
    assert_eq!(long.len(), 253);
    assert_eq!(faults(graph(&json!({ "tenant": long }))), []);
    assert_eq!(
        keys(graph(&json!({ "tenant": format!("a.{long}") }))),
        ["tenant"]
    );
    assert_eq!(keys(graph(&json!({ "client_id": null }))), ["client_id"]);
    assert_eq!(
        keys(graph(&json!({ "client_secret": null }))),
        ["client_secret"]
    );
    assert_eq!(keys(graph(&json!({ "user": "nobody" }))), ["user"]);
    assert_eq!(
        keys(graph(&json!({ "max_bytes": GRAPH_BYTES + 1 }))),
        ["max_bytes"]
    );
}

#[test]
fn the_most_bytes_microsoft_graph_takes_in_one_request_is_a_setting_bounding_max_bytes() {
    assert_eq!(graph(&json!({})).largest(), GRAPH_BYTES);
    assert_eq!(GRAPH_MOST, 150_000_000);
    let raised = graph(&json!({ "request_bytes": GRAPH_MOST, "max_bytes": GRAPH_MOST }));
    assert_eq!(faults(raised.clone()), []);
    assert_eq!((raised.largest(), raised.most()), (GRAPH_MOST, GRAPH_MOST));
    assert_eq!(
        keys(graph(
            &json!({ "request_bytes": GRAPH_BYTES, "max_bytes": GRAPH_BYTES + 1 })
        )),
        ["max_bytes"]
    );
    let lowered = graph(&json!({ "request_bytes": FEWEST_BYTES }));
    assert_eq!(faults(lowered.clone()), []);
    assert_eq!(lowered.most(), FEWEST_BYTES);
    assert_eq!(graph(&json!({})).most(), MOST_BYTES);
    for outside in [FEWEST_BYTES - 1, GRAPH_MOST + 1] {
        let refused = graph(&json!({ "request_bytes": outside }));
        assert_eq!(refused.largest(), GRAPH_BYTES);
        assert_eq!(
            keyed(refused),
            [(
                Some("request_bytes".to_owned()),
                format!(
                    "Exchange Online takes messages of at most {GRAPH_MOST} bytes, and a message \
                     needs at least {FEWEST_BYTES}; give a bound between them"
                )
            )]
        );
    }
    let elsewhere = gmail(&json!({ "request_bytes": GRAPH_MOST }));
    assert_eq!(elsewhere.largest(), GMAIL_BYTES);
    assert_eq!(keys(elsewhere), ["request_bytes"]);
}

#[test]
fn each_key_of_other_transports_is_refused_naming_the_transports_whose_it_is() {
    let said = keyed(gmail(&json!({ "region": "eu" })));
    assert_eq!(
        said,
        [(
            Some("region".to_owned()),
            "Gmail takes no region, a key of Amazon SES and Mailgun alone; drop it".to_owned()
        )]
    );
    let said = keyed(mailgun(&json!({ "blind_copies": "header" })));
    assert_eq!(
        said,
        [(
            Some("blind_copies".to_owned()),
            "Mailgun takes no blind_copies, a key of Gmail and Microsoft Graph alone; drop it"
                .to_owned()
        )]
    );
    for (key, value) in [
        ("client_id", json!("c")),
        ("client_secret", json!({ "secret": "S" })),
        ("user", json!("a@example.org")),
        ("refresh_token", json!({ "secret": "R" })),
        ("service_account", json!("a@example.org")),
        ("private_key", json!({ "secret": "K" })),
        ("tenant", json!("contoso.com")),
        ("cloud", json!("dod")),
    ] {
        assert!(
            keys(mailgun(&json!({ key: value }))).contains(&key.to_owned()),
            "{key}"
        );
    }
    for (key, value) in [("tenant", json!("contoso.com")), ("cloud", json!("china"))] {
        assert_eq!(keys(gmail(&json!({ key: value }))), [key]);
    }
    for (key, value) in [
        ("refresh_token", json!({ "secret": "R" })),
        ("service_account", json!("a@example.org")),
        ("private_key", json!({ "secret": "K" })),
        ("domain", json!("mg.example.org")),
    ] {
        assert_eq!(keys(graph(&json!({ key: value }))), [key]);
    }
}

#[test]
fn a_route_s_blind_copies_through_a_transport_reading_fields_alone_are_refused_unless_the_table_says_how()
 {
    for options in [gmail(&json!({})), graph(&json!({}))] {
        let said = placed(&options, &every());
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].key.as_deref(), Some("bcc"));
        assert!(
            said[0].message.contains("blind_copies = \"separate\""),
            "{said:?}"
        );
        assert_eq!(placed(&options, &json!({ "to": "a@example.org" })), []);
        let mut separately = every();
        separately["separately"] = json!(true);
        assert_eq!(placed(&options, &separately), []);
        assert_eq!(
            placed(
                &options,
                &json!({ "bcc": "a@example.org", "separately": false })
            )
            .len(),
            1
        );
    }
    for mode in ["separate", "header"] {
        assert_eq!(
            placed(&gmail(&json!({ "blind_copies": mode })), &every()),
            []
        );
    }
    assert_eq!(
        placed(&gmail(&json!({ "blind_copies": "refuse" })), &every()).len(),
        1
    );
    assert_eq!(placed(&mailgun(&json!({})), &every()), []);
}

#[test]
fn a_route_s_messages_are_copied_as_its_table_and_its_route_say() {
    let count = |options: &DestinationOptions, written: &Value| {
        reached(options, written, vec![secret("READ")])
            .map(|email| {
                email
                    .mailings()
                    .iter()
                    .map(|mailing| (mailing.reaches.len(), mailing.blind))
                    .collect::<Vec<_>>()
            })
            .unwrap()
    };
    let mut separately = every();
    separately["separately"] = json!(true);
    assert_eq!(
        count(&mailgun(&json!({})), &separately),
        [(1, false), (1, false), (1, false)]
    );
    assert_eq!(
        count(&gmail(&json!({})), &separately),
        [(1, false), (1, false), (1, true)]
    );
    assert_eq!(count(&mailgun(&json!({})), &every()), [(3, false)]);
    assert_eq!(count(&gmail(&json!({})), &every()), [(3, false)]);
    assert_eq!(
        count(&gmail(&json!({ "blind_copies": "separate" })), &every()),
        [(2, false), (1, true)]
    );
    assert_eq!(
        count(&graph(&json!({ "blind_copies": "header" })), &every()),
        [(3, true)]
    );
}

#[test]
fn doctor_says_a_header_relies_on_the_provider_to_remove_the_blind_copies() {
    let header = gmail(&json!({ "blind_copies": "header" }));
    assert_eq!(header.notes(), [format!("{HEADER_NOTE}.")]);
    assert!(
        HEADER_NOTE
            .contains("a provider that does not remove it shows every recipient the blind copies"),
        "{HEADER_NOTE}"
    );
    assert_eq!(
        gmail(&json!({ "blind_copies": "separate" })).notes().len(),
        0
    );
    assert_eq!(
        graph(&json!({ "blind_copies": "header" })).notes(),
        [format!("{HEADER_NOTE}."), format!("{GRAPH_NOTE}.")]
    );
}

#[test]
fn an_address_beyond_ascii_is_written_only_where_the_table_allows_it_on_a_transport_documenting_it()
{
    let international = json!("herald <rélease@mg.example.org>");
    assert_eq!(keys(mailgun(&json!({ "from": international }))), ["from"]);
    assert_eq!(
        keys(mailgun(&json!({ "reply_to": "jö@example.org" }))),
        ["reply_to"]
    );
    assert_eq!(
        faults(mailgun(
            &json!({ "from": international, "utf8_addresses": true })
        )),
        []
    );
    assert_eq!(faults(mailgun(&json!({ "utf8_addresses": false }))), []);
    assert_eq!(
        Transport::Mailgun
            .utf8()
            .map(|page| page.contains("internationalization")),
        Ok(true)
    );
    for options in [
        gmail(&json!({ "utf8_addresses": true })),
        graph(&json!({ "utf8_addresses": true })),
    ] {
        assert_eq!(keys(options), ["utf8_addresses"]);
    }
    let ses = table(
        json!({ "transport": "ses", "from": "a@example.org", "region": "eu-west-1" }),
        &json!({ "utf8_addresses": true }),
    );
    let said = keyed(ses);
    assert_eq!(said.len(), 1);
    assert!(
        said[0].1.contains("ASCII alone") && said[0].1.contains("send-email-raw"),
        "{said:?}"
    );
    let route = json!({ "to": "jö@example.org", "cc": "ok@example.org", "bcc": "wö@example.org" });
    let said: Vec<Option<String>> = placed(&mailgun(&json!({})), &route)
        .into_iter()
        .map(|fault| fault.key)
        .collect();
    assert_eq!(said, [Some("to".to_owned()), Some("bcc".to_owned())]);
    assert_eq!(
        placed(&mailgun(&json!({ "utf8_addresses": true })), &route),
        []
    );
}

#[test]
fn a_route_written_with_separately_reads_back_as_written() {
    let written = route(&json!({ "to": "a@example.org", "separately": true }));
    let text = herald_kinds::Placement::written(&written).unwrap();
    assert!(text.contains("\"separately\":true"), "{text}");
    let recalled = gmail(&json!({})).recalled(&text).unwrap();
    assert_eq!(recalled.of::<RouteOptions>(), Some(&written));
    let unsaid =
        herald_kinds::Placement::written(&route(&json!({ "to": "a@example.org" }))).unwrap();
    assert!(!unsaid.contains("separately"), "{unsaid}");
}

fn sent_through(email: &Email) -> Vec<lunarlight_http::Request> {
    let http = herald_testing::ScriptedHttp::new(vec![
        crate::common::token(3600),
        crate::common::answer(202, &[], ""),
    ]);
    let _ = crate::common::sent(email, &http, &herald_core::Step::Post);
    http.requests()
}

#[test]
fn a_graph_or_service_account_table_sends_from_its_user_else_from_s_address() {
    let to = json!({ "to": "team@example.org" });
    for (extra, mailbox) in [
        (json!({}), "releases%40contoso.com"),
        (
            json!({ "user": "shared@contoso.com" }),
            "shared%40contoso.com",
        ),
    ] {
        let email = reached(&graph(&extra), &to, Vec::new()).unwrap();
        let requests = sent_through(&email);
        assert_eq!(
            requests[1].url.redacted(),
            format!("https://graph.microsoft.com/v1.0/users/{mailbox}/sendMail")
        );
    }
    let china = reached(&graph(&json!({ "cloud": "china" })), &to, Vec::new()).unwrap();
    assert!(
        sent_through(&china)[0]
            .url
            .redacted()
            .starts_with("https://login.chinacloudapi.cn/contoso.onmicrosoft.com/")
    );
    for (extra, user) in [
        (json!({}), "releases@example.org"),
        (json!({ "user": "other@example.org" }), "other@example.org"),
    ] {
        let email = reached_with(
            herald_testing::rsa_key("CREDENTIAL", 5),
            &delegated(&extra),
            &to,
            Vec::new(),
        )
        .unwrap();
        let form = crate::common::body(&sent_through(&email)[0]);
        let assertion = crate::common::field(&form, "assertion").unwrap();
        let claims = assertion.split('.').nth(1).unwrap();
        let claims: Value = serde_json::from_slice(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(claims)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(claims["sub"], user);
    }
    let refreshed = reached(&gmail(&json!({})), &to, vec![secret("GMAIL_CLIENT_SECRET")]).unwrap();
    let form = crate::common::body(&sent_through(&refreshed)[0]);
    assert_eq!(
        crate::common::field(&form, "client_secret"),
        Some(["va", "lue"].concat())
    );
    assert_eq!(
        crate::common::field(&form, "refresh_token"),
        Some(["va", "lue"].concat())
    );
}
