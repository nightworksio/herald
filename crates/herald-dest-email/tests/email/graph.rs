//! Email through Microsoft Graph: the app's token, held in memory, each part
//! sent whole in base64 from its user's mailbox, each answer read back, each
//! cloud's hosts alone, and what the doctor's probe asks.

use herald_core::{Facts, Sent, Step};
use herald_dest_email::{Email, GRAPH_BYTES, Graph, Registered};
use herald_kinds::{Probe, Reach};
use herald_oauth::microsoft::Cloud;
use herald_ports::Base;
use herald_testing::ScriptedHttp;
use jiff::SignedDuration;
use lunarlight_crypto::encode_base64;
use lunarlight_http::Method;
use lunarlight_secret::Secret;
use serde_json::json;

use crate::common::{
    answer, body, email_named, field, header, json, probed, sent, token, undeclared_by,
};

fn app(cloud: Cloud, tenant: &str) -> Registered {
    Registered {
        cloud,
        tenant: tenant.to_owned(),
        client_id: "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9".to_owned(),
        client_secret: Secret::named("GRAPH_CLIENT_SECRET", ["cl1", "3nt"].concat()),
    }
}

fn graph(cloud: Cloud) -> Email {
    email_named(Graph::new(
        app(cloud, "contoso.onmicrosoft.com"),
        "releases@example.org",
    ))
}

#[test]
fn an_app_signs_in_once_and_each_part_is_sent_whole_in_base64_from_its_user_s_mailbox() {
    let email = graph(Cloud::Public);
    let http = ScriptedHttp::new(vec![
        token(3600),
        answer(202, &[], ""),
        answer(202, &[], ""),
    ]);
    assert_eq!(
        sent(&email, &http, &Step::Post),
        Sent::Landed(Facts::default())
    );
    assert_eq!(
        sent(&email, &http, &Step::Chunk(1)),
        Sent::Landed(Facts::default())
    );
    let requests = http.requests();
    assert_eq!(
        undeclared_by(&requests, &[("transport", "graph")]),
        Vec::<String>::new()
    );
    assert_eq!(requests.len(), 3, "one sign-in for both parts");
    assert_eq!(
        requests[0].url.redacted(),
        "https://login.microsoftonline.com/contoso.onmicrosoft.com/oauth2/v2.0/token"
    );
    let form = body(&requests[0]);
    assert_eq!(
        field(&form, "scope").as_deref(),
        Some("https://graph.microsoft.com/.default")
    );
    assert_eq!(field(&form, "client_secret"), Some(["cl1", "3nt"].concat()));
    for send in &requests[1..] {
        assert_eq!(send.method, Method::Post);
        assert_eq!(
            send.url.redacted(),
            "https://graph.microsoft.com/v1.0/users/releases%40example.org/sendMail"
        );
        assert_eq!(header(send, "Content-Type").as_deref(), Some("text/plain"));
        assert_eq!(
            header(send, "Authorization").as_deref(),
            Some("Bearer [REDACTED:the Microsoft Graph sender's token]")
        );
        let message = body(send);
        assert!(
            message
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+/=".contains(&byte))
        );
    }
    let message = first_message(&body(&requests[1]));
    assert!(message.starts_with("Date: "), "{message}");
    assert_eq!(body(&requests[1]), encode_base64(message.as_bytes()));
}

fn first_message(encoded: &str) -> String {
    use base64::Engine as _;
    String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap(),
    )
    .unwrap()
}

#[test]
fn the_message_in_base64_holds_to_and_cc_and_no_blind_copy() {
    let http = ScriptedHttp::new(vec![token(3600), answer(202, &[], "")]);
    let _ = sent(&graph(Cloud::Public), &http, &Step::Post);
    let message = first_message(&body(&http.requests()[1]));
    assert!(message.contains("Cc: <lead@example.org>"), "{message}");
    assert!(!message.contains("hidden@example.org"), "{message}");
}

#[test]
fn each_cloud_signs_in_and_sends_at_its_own_hosts_alone() {
    for (cloud, login, graph_host) in [
        (
            Cloud::Public,
            "https://login.microsoftonline.com",
            "https://graph.microsoft.com",
        ),
        (
            Cloud::GccHigh,
            "https://login.microsoftonline.us",
            "https://graph.microsoft.us",
        ),
        (
            Cloud::Dod,
            "https://login.microsoftonline.us",
            "https://dod-graph.microsoft.us",
        ),
        (
            Cloud::China,
            "https://login.chinacloudapi.cn",
            "https://microsoftgraph.chinacloudapi.cn",
        ),
    ] {
        let email = graph(cloud);
        assert_eq!(
            email.base(),
            Base::Among(&[login.to_owned(), graph_host.to_owned()])
        );
        let http = ScriptedHttp::new(vec![token(3600), answer(202, &[], "")]);
        let _ = sent(&email, &http, &Step::Post);
        let requests = http.requests();
        assert!(requests[0].url.redacted().starts_with(login), "{cloud:?}");
        assert_eq!(
            field(&body(&requests[0]), "scope"),
            Some(format!("{graph_host}/.default"))
        );
        assert!(
            requests[1].url.redacted().starts_with(graph_host),
            "{cloud:?}"
        );
    }
}

#[test]
fn each_answer_is_named_by_its_status_and_graph_s_code_alone() {
    for (given, starts, missing) in [
        (
            json(
                400,
                &json!({ "error": { "code": "ErrorMimeContentInvalidBase64String", "message": "secret words" } }),
            ),
            "Microsoft Graph refused it with 400: ErrorMimeContentInvalidBase64String",
            "secret words",
        ),
        (
            json(
                403,
                &json!({ "error": { "code": "Error Access", "message": "m" } }),
            ),
            "Microsoft Graph refused it with 403",
            "Error Access",
        ),
        (
            json(403, &json!({ "error": { "code": "A".repeat(65) } })),
            "Microsoft Graph refused it with 403",
            "AAAA",
        ),
    ] {
        let http = ScriptedHttp::new(vec![token(3600), given]);
        let Sent::Refused(why) = sent(&graph(Cloud::Public), &http, &Step::Post) else {
            panic!("not refused");
        };
        assert!(why.starts_with(starts), "{why}");
        assert!(!why.contains(missing), "{why}");
    }
    let http = ScriptedHttp::new(vec![
        token(3600),
        json(400, &json!({ "error": { "code": "A".repeat(64) } })),
    ]);
    let Sent::Refused(why) = sent(&graph(Cloud::Public), &http, &Step::Post) else {
        panic!("not refused");
    };
    assert!(why.contains(&"A".repeat(64)), "{why}");
    let http = ScriptedHttp::new(vec![token(3600), answer(429, &[("Retry-After", "4")], "")]);
    assert_eq!(
        sent(&graph(Cloud::Public), &http, &Step::Post),
        Sent::RetryAfter(SignedDuration::from_secs(4))
    );
}

#[test]
fn a_tenant_or_user_that_is_no_path_segment_sends_nothing() {
    let email = email_named(Graph::new(app(Cloud::Public, ".."), "releases@example.org"));
    let http = ScriptedHttp::new(Vec::new());
    assert!(matches!(sent(&email, &http, &Step::Post), Sent::Refused(_)));
    assert_eq!(http.requests().len(), 0);
    let (probes, requests) = probed(&email, Vec::new());
    assert!(matches!(&probes[..], [Probe::Credential(_)]));
    assert_eq!(requests.len(), 0);
    let email = email_named(Graph::new(
        app(Cloud::Public, "contoso.onmicrosoft.com"),
        "..",
    ));
    let http = ScriptedHttp::new(vec![token(3600)]);
    assert!(matches!(sent(&email, &http, &Step::Post), Sent::Refused(_)));
    assert_eq!(http.requests().len(), 1);
}

#[test]
fn a_redirect_is_never_followed_with_a_credential() {
    let moved = || answer(307, &[("Location", "https://elsewhere.example/")], "");
    let http = ScriptedHttp::new(vec![moved()]);
    assert!(matches!(
        sent(&graph(Cloud::Public), &http, &Step::Post),
        Sent::Refused(_)
    ));
    assert_eq!(http.requests().len(), 1);
    let http = ScriptedHttp::new(vec![token(3600), moved()]);
    assert!(matches!(
        sent(&graph(Cloud::Public), &http, &Step::Post),
        Sent::Refused(_)
    ));
    assert_eq!(http.requests().len(), 2);
}

#[test]
fn a_refusal_is_graph_s_own_where_its_error_names_a_code_and_nothing_shows_a_secret() {
    let email = graph(Cloud::Public);
    assert!(email.declines(&answer(
        400,
        &[],
        r#"{"error":{"code":"ErrorX","message":"m"}}"#
    )));
    assert!(!email.declines(&answer(400, &[], r#"{"error":{"code":4}}"#)));
    assert!(!email.declines(&answer(400, &[], r#"{"error":"x"}"#)));
    assert!(!email.declines(&answer(400, &[], "<html>")));
    let shown = format!("{email:?}");
    assert!(!shown.contains("cl1"), "{shown}");
    assert_eq!(email.carrier(), email.clone().carrier());
    assert_ne!(email.carrier(), graph(Cloud::Public).carrier());
    assert_eq!(GRAPH_BYTES, 3_000_000);
}

#[test]
fn the_doctor_asks_for_a_token_alone() {
    let (probes, requests) = probed(&graph(Cloud::Public), vec![token(3600)]);
    assert_eq!(probes, [Probe::Taken]);
    assert_eq!(requests.len(), 1);
    let (probes, _) = probed(
        &graph(Cloud::Public),
        vec![json(
            401,
            &json!({ "error": "invalid_client", "error_codes": [7_000_215] }),
        )],
    );
    assert!(
        matches!(&probes[..], [Probe::Credential(why)] if why.contains("invalid_client (AADSTS7000215)"))
    );
    let (probes, _) = probed(&graph(Cloud::Public), Vec::new());
    assert!(matches!(&probes[..], [Probe::Credential(_)]), "{probes:?}");
}
