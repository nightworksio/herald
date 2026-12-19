//! Email through Gmail: the token each grant asks for, held in memory, each
//! part sent whole as an upload carrying it, each answer read back, and what
//! the doctor's probe asks.

use herald_core::{Facts, Sent, Step, Waits};
use herald_dest_email::{Email, Gmail, Grant, SEND_SCOPE};
use herald_kinds::{Probe, Reach};
use herald_ports::Base;
use herald_testing::ScriptedHttp;
use jiff::SignedDuration;
use lunarlight_crypto::decode_base64url;
use lunarlight_http::Method;
use lunarlight_mail::vendors::MOST_GMAIL_BYTES as GMAIL_BYTES;
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use crate::common::{
    answer, body, email_named, field, header, json, minted, now, probed, sent, token, undeclared_by,
};

const SEND: &str =
    "https://gmail.googleapis.com/upload/gmail/v1/users/me/messages/send?uploadType=media";

fn refreshed(client_secret: bool) -> Email {
    email_named(Gmail::new(Grant::Refresh {
        client_id: "client.apps.googleusercontent.com".to_owned(),
        client_secret: client_secret
            .then(|| Secret::named("GMAIL_CLIENT_SECRET", ["cl1", "3nt"].concat())),
        refresh_token: Secret::named("GMAIL_REFRESH_TOKEN", ["r3f", "r3sh"].concat()),
    }))
}

fn delegated(key: &str) -> Email {
    email_named(Gmail::new(Grant::Delegated {
        service_account: "herald@project.iam.gserviceaccount.com".to_owned(),
        user: "releases@example.org".to_owned(),
        private_key: herald_testing::rsa_key(key, 5),
    }))
}

#[test]
fn a_refresh_token_is_exchanged_once_and_its_token_carries_each_part_whole() {
    let email = refreshed(true);
    let http = ScriptedHttp::new(vec![
        token(3600),
        json(200, &json!({ "id": "18c1", "threadId": "18c1" })),
        json(200, &json!({ "id": "18c2" })),
    ]);
    assert_eq!(
        sent(&email, &http, &Step::Post),
        Sent::Landed(Facts {
            message: Some("18c1".to_owned()),
            ..Facts::default()
        })
    );
    assert!(matches!(
        sent(&email, &http, &Step::Chunk(1)),
        Sent::Landed(_)
    ));
    let requests = http.requests();
    assert_eq!(
        undeclared_by(&requests, &[("transport", "gmail")]),
        Vec::<String>::new()
    );
    assert_eq!(requests.len(), 3, "one sign-in for both parts");
    let signing_in = &requests[0];
    assert_eq!(
        signing_in.url.redacted(),
        "https://oauth2.googleapis.com/token"
    );
    assert!(signing_in.sealed);
    let form = body(signing_in);
    assert_eq!(field(&form, "grant_type").as_deref(), Some("refresh_token"));
    assert_eq!(
        field(&form, "client_id").as_deref(),
        Some("client.apps.googleusercontent.com")
    );
    assert_eq!(field(&form, "client_secret"), Some(["cl1", "3nt"].concat()));
    assert_eq!(
        field(&form, "refresh_token"),
        Some(["r3f", "r3sh"].concat())
    );
    for (at, upload) in requests[1..].iter().enumerate() {
        assert_eq!(upload.method, Method::Post);
        assert_eq!(upload.url.redacted(), SEND);
        assert_eq!(
            header(upload, "Content-Type").as_deref(),
            Some("message/rfc822")
        );
        assert_eq!(
            header(upload, "Authorization").as_deref(),
            Some("Bearer [REDACTED:GMAIL_SENDER_TOKEN]")
        );
        let message = body(upload);
        assert!(
            message.contains("To: \"Team\" <team@example.org>, <ops@example.org>"),
            "{at}"
        );
        assert!(!message.contains("hidden@example.org"), "{at}");
        assert!(!format!("{upload}").contains(&minted()));
    }
    let without = refreshed(false);
    let http = ScriptedHttp::new(vec![token(3600), json(200, &json!({}))]);
    let _ = sent(&without, &http, &Step::Post);
    assert_eq!(field(&body(&http.requests()[0]), "client_secret"), None);
}

#[test]
fn a_service_account_signs_an_assertion_for_its_user_with_its_key_and_exchanges_it() {
    let email = delegated("GMAIL_PRIVATE_KEY");
    let http = ScriptedHttp::new(vec![token(3600), json(200, &json!({ "id": "1" }))]);
    assert!(matches!(sent(&email, &http, &Step::Post), Sent::Landed(_)));
    let form = body(&http.requests()[0]);
    assert_eq!(
        field(&form, "grant_type").as_deref(),
        Some("urn:ietf:params:oauth:grant-type:jwt-bearer")
    );
    let assertion = field(&form, "assertion").unwrap();
    let [head, claims, signature] = assertion.split('.').collect::<Vec<_>>()[..] else {
        panic!("{assertion} is no JWT");
    };
    let decoded = |part: &str| decode_base64url(part).unwrap();
    let said: Value = serde_json::from_slice(&decoded(claims)).unwrap();
    assert_eq!(said["iss"], "herald@project.iam.gserviceaccount.com");
    assert_eq!(said["sub"], "releases@example.org");
    assert_eq!(said["scope"], SEND_SCOPE);
    assert_eq!(said["iat"], now().as_second());
    assert_eq!(
        decoded(signature),
        [
            b"RsaPkcs1Sha256|".as_slice(),
            &herald_testing::rsa_der(5),
            format!("|{head}.{claims}").as_bytes()
        ]
        .concat()
    );
}

#[test]
fn a_key_that_cannot_sign_sends_nothing_and_says_so() {
    let http = ScriptedHttp::new(Vec::new());
    let Sent::Refused(why) = sent(&delegated("BAD"), &http, &Step::Post) else {
        panic!("not refused");
    };
    assert!(
        why.starts_with("the service account's key could not sign"),
        "{why}"
    );
    assert_eq!(http.requests().len(), 0);
    let (probes, requests) = probed(&delegated("BAD"), Vec::new());
    assert!(matches!(&probes[..], [Probe::Credential(why)] if why.contains("could not sign")));
    assert_eq!(requests.len(), 0);
}

#[test]
fn a_refused_sign_in_sends_no_message_and_names_google_s_error_alone() {
    let http = ScriptedHttp::new(vec![json(
        400,
        &json!({ "error": "invalid_grant", "error_description": "Token has been expired or revoked." }),
    )]);
    let Sent::Refused(why) = sent(&refreshed(true), &http, &Step::Post) else {
        panic!("not refused");
    };
    assert!(
        why.contains("Google's sign-in service") && why.contains("invalid_grant"),
        "{why}"
    );
    assert!(!why.contains("revoked"), "{why}");
    assert_eq!(http.requests().len(), 1);
}

#[test]
fn each_answer_is_read_by_its_status_and_no_message_of_it_is_repeated() {
    for (given, said) in [
        (
            answer(429, &[("Retry-After", "9")], ""),
            Sent::RetryAfter(SignedDuration::from_secs(9)),
        ),
        (
            json(
                400,
                &json!({ "error": { "code": 400, "message": "secret words" } }),
            ),
            Sent::Refused("Gmail refused it with 400".to_owned()),
        ),
    ] {
        let http = ScriptedHttp::new(vec![token(3600), given]);
        let got = sent(&refreshed(true), &http, &Step::Post);
        match (&got, &said) {
            (Sent::Refused(got), Sent::Refused(said)) => {
                assert!(got.starts_with(said), "{got}");
                assert!(!got.contains("secret words"), "{got}");
            }
            _ => assert_eq!(got, said),
        }
    }
}

#[test]
fn a_rate_limit_gmail_answers_with_403_waits_and_another_refusal_names_its_reason() {
    let limited = json(
        403,
        &json!({ "error": { "code": 403, "errors": [{ "reason": "rateLimitExceeded" }] } }),
    );
    let http = ScriptedHttp::new(vec![token(3600), limited]);
    assert_eq!(
        sent(&refreshed(true), &http, &Step::Post),
        Sent::RetryAfter(Waits::DEFAULT.limited)
    );
    let invalid = json(
        400,
        &json!({ "error": { "code": 400, "message": "secret words", "errors": [{ "reason": "invalidArgument" }] } }),
    );
    let http = ScriptedHttp::new(vec![token(3600), invalid]);
    assert_eq!(
        sent(&refreshed(true), &http, &Step::Post),
        Sent::Refused("Gmail refused it with 400: invalidArgument".to_owned())
    );
}

#[test]
fn a_redirect_is_never_followed_with_a_credential() {
    let moved = || answer(307, &[("Location", "https://elsewhere.example/token")], "");
    let http = ScriptedHttp::new(vec![moved()]);
    assert!(matches!(
        sent(&refreshed(true), &http, &Step::Post),
        Sent::Refused(_)
    ));
    assert_eq!(http.requests().len(), 1);
    let http = ScriptedHttp::new(vec![token(3600), moved()]);
    assert!(matches!(
        sent(&refreshed(true), &http, &Step::Post),
        Sent::Refused(_)
    ));
    assert_eq!(http.requests().len(), 2);
}

#[test]
fn it_reaches_google_s_sign_in_and_gmail_alone_and_shows_no_secret() {
    let email = refreshed(true);
    assert_eq!(
        email.base(),
        Base::Among(&[
            "https://oauth2.googleapis.com/token".to_owned(),
            "https://gmail.googleapis.com".to_owned()
        ])
    );
    let shown = format!("{email:?}");
    assert!(!shown.contains("r3f") && !shown.contains("cl1"), "{shown}");
    assert_eq!(email.carrier(), email.clone().carrier());
    assert_ne!(email.carrier(), refreshed(true).carrier());
    assert_eq!(GMAIL_BYTES, 36_700_160);
}

#[test]
fn a_refusal_is_google_s_own_where_its_error_names_a_code() {
    let email = refreshed(true);
    let google = |body: &str| answer(400, &[("Content-Type", "application/json")], body);
    assert!(email.declines(&google(r#"{"error":{"code":400,"message":"m"}}"#)));
    assert!(!email.declines(&answer(400, &[], r#"{"error":{"code":400}}"#)));
    assert!(!email.declines(&google(r#"{"error":{"code":"400"}}"#)));
    assert!(!email.declines(&google(r#"{"error":"invalid_grant"}"#)));
    assert!(!email.declines(&google("not json")));
}

#[test]
fn the_doctor_asks_for_a_token_alone() {
    let (probes, requests) = probed(&refreshed(true), vec![token(3600)]);
    assert_eq!(probes, [Probe::Taken]);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].url.redacted(),
        "https://oauth2.googleapis.com/token"
    );
    let (probes, _) = probed(&delegated("GMAIL_PRIVATE_KEY"), vec![token(60)]);
    assert_eq!(probes, [Probe::Taken]);
    let (probes, _) = probed(
        &refreshed(true),
        vec![json(401, &json!({ "error": "invalid_client" }))],
    );
    assert!(matches!(&probes[..], [Probe::Credential(why)] if why.contains("invalid_client")));
    let (probes, _) = probed(&refreshed(true), Vec::new());
    assert!(matches!(&probes[..], [Probe::Credential(_)]), "{probes:?}");
}
