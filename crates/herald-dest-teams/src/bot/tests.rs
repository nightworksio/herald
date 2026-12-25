use herald_core::{Facts, status};
use jiff::SignedDuration;
use lunarlight_http::Headers;

use super::*;
use crate::cloud::Cloud;

fn password() -> Secret<String> {
    Secret::named("HERALD_TEAMS_APP_PASSWORD", ["p&", "1 ="].concat())
}

fn bot(threads: Option<bool>) -> Bot {
    Bot::new(
        "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9",
        password(),
        Cloud::Public.hosts(),
        &RouteOptions {
            conversation: Some("19:abc@thread.tacv2".to_owned()),
            threads,
            ..RouteOptions::default()
        },
    )
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body.as_bytes().to_vec())
}

#[test]
fn a_sign_in_asks_its_tenant_for_its_scope_s_default_with_its_body_sealed() {
    let request = bot(None).signing_in().unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.redacted(),
        "https://login.microsoftonline.com/botframework.com/oauth2/v2.0/token"
    );
    assert!(request.sealed);
    assert_eq!(request.most, Some(herald_oauth::TOKEN_ANSWER));
    assert_eq!(
        String::from_utf8(request.body).unwrap(),
        [
            "grant_type=client_credentials",
            "&client_id=0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9",
            "&client_secret=p%261%20%3D",
            "&scope=https%3A%2F%2Fapi.botframework.com%2F.default",
        ]
        .concat()
    );
    let unnamed = Bot {
        tenant: "..".to_owned(),
        ..bot(None)
    };
    assert_eq!(
        unnamed.signing_in().unwrap_err(),
        Declined::Unnamed("bot's tenant")
    );
}

#[test]
fn an_answer_names_its_message_waits_on_412_and_names_a_refusal() {
    let waits = Waits::DEFAULT;
    assert_eq!(
        bot(None).read(&Step::Post, &answer(201, r#"{"id":"1:9"}"#), waits),
        Sent::Landed(Facts {
            message: Some("1:9".to_owned()),
            ..Facts::default()
        })
    );
    for body in ["", r#"{"id":""}"#, r#"{"id":7}"#, "{}"] {
        assert_eq!(
            bot(None).read(&Step::Post, &answer(200, body), waits),
            Sent::Landed(Facts::default()),
            "{body}"
        );
    }
    assert_eq!(
        bot(None).read(&Step::Post, &answer(status::PRECONDITION_FAILED, ""), waits),
        Sent::RetryAfter(waits.outage)
    );
    let mut named = answer(status::PRECONDITION_FAILED, "");
    named.headers.add("Retry-After", SecretText::plain("9"));
    assert_eq!(
        bot(None).read(&Step::Post, &named, waits),
        Sent::RetryAfter(SignedDuration::from_secs(9))
    );
    assert_eq!(
        bot(None).read(
            &Step::Post,
            &answer(
                413,
                r#"{"error":{"code":"MessageSizeTooBig","message":"too big"}}"#
            ),
            waits
        ),
        Sent::Refused("Microsoft Teams refused it with 413: MessageSizeTooBig: too big".to_owned())
    );
}

#[test]
fn a_threaded_bot_reads_a_deletion_as_done_unless_refused() {
    let waits = Waits::DEFAULT;
    let threaded = bot(Some(true));
    assert_eq!(
        threaded.read(&Step::Delete(0), &answer(200, ""), waits),
        Sent::Landed(Facts::default())
    );
    assert_eq!(
        threaded.read(&Step::Delete(0), &answer(status::NOT_FOUND, ""), waits),
        Sent::Landed(Facts::default())
    );
    assert_eq!(
        threaded.read(
            &Step::Delete(0),
            &answer(status::PRECONDITION_FAILED, ""),
            waits
        ),
        Sent::RetryAfter(waits.outage)
    );
}

#[test]
fn only_the_bot_framework_s_own_error_envelope_declines() {
    assert!(declines(&answer(
        403,
        r#"{"error":{"code":"BotNotInConversationRoster","message":"m"}}"#
    )));
    for body in [
        r#"{"error":{"code":403}}"#,
        r#"{"error":"forbidden"}"#,
        r#"{"errorCode":209,"message":"m"}"#,
        "<html></html>",
    ] {
        assert!(!declines(&answer(403, body)), "{body}");
    }
}

#[test]
fn it_reaches_its_sign_in_service_and_service_url_and_shows_neither_secret_nor_token() {
    let bot = bot(Some(true));
    assert_eq!(
        bot.bases(),
        [
            "https://login.microsoftonline.com".to_owned(),
            "https://smba.trafficmanager.net".to_owned()
        ]
    );
    assert!(bot.threads());
    let shown = format!("{bot:?}");
    assert!(
        shown.contains("[REDACTED:HERALD_TEAMS_APP_PASSWORD]") && !shown.contains("p&"),
        "{shown}"
    );
    assert_eq!(bot, bot.clone());
    assert_ne!(
        bot,
        Bot {
            threads: false,
            ..bot.clone()
        }
    );
}

#[test]
fn a_sign_in_that_gave_no_token_says_why_an_answer_goes_unsent() {
    assert_eq!(
        SERVICE.unsigned(Sent::RetryAfter(SignedDuration::from_secs(7))),
        "Microsoft's sign-in service asked herald to wait 7s to sign in"
    );
    assert_eq!(
        SERVICE.unsigned(Sent::Refused("invalid_client (AADSTS7000215)".to_owned())),
        "invalid_client (AADSTS7000215)"
    );
    assert_eq!(
        SERVICE.unsigned(Sent::Landed(Facts::default())),
        "Microsoft's sign-in service answered with no token herald can send"
    );
}

#[test]
fn the_bot_s_token_is_named_as_the_scrubber_leaves_a_name() {
    assert!(lunarlight_redact::reference::is_reference(SERVICE.token));
}
