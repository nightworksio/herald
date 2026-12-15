use std::future::ready;

use herald_core::itself::USER_AGENT;
use jiff::Timestamp;
use lunarlight_http::{Headers, UnansweredKind};

use super::*;

#[test]
fn a_wiped_answer_holds_nothing_of_its_body() {
    let mut answer = Response::new(200, Headers::new(), b"held".to_vec());
    answer.wipe();
    assert_eq!(answer.whole(), b"");
}

#[test]
fn a_request_reads_as_much_as_herald_lets_any_request_read() {
    let request = || request(Method::Get, SecretText::plain("https://example.org"));
    assert_eq!(request().reads(), Outbound::BODY_MOST);
    assert_eq!(request().within(Outbound::BODY).reads(), Outbound::BODY);
    assert_eq!(request().at_most(10).within(20).reads(), 10);
}

fn answered(headers: &[(&str, &str)]) -> Response {
    Response::new(429, Headers::received(headers.iter().copied()), Vec::new())
}

const SENT: (&str, &str) = ("Date", "Sun, 08 Nov 2026 22:00:00 GMT");

#[test]
fn an_answer_s_fields_are_its_headers_in_the_order_and_case_received_each_value_as_written() {
    let fields = answered(&[
        ("Retry-After", "30"),
        ("X-Token", "hunter2"),
        ("Date", "now"),
    ])
    .fields();
    assert_eq!(
        fields,
        [
            ("Retry-After".to_owned(), "30".to_owned()),
            ("X-Token".to_owned(), "hunter2".to_owned()),
            ("Date".to_owned(), "now".to_owned()),
        ]
    );
}

#[test]
fn only_401_and_403_refuse_a_credential() {
    let refuses = |status| {
        Response {
            most: usize::MAX,
            status,
            ..answered(&[])
        }
        .refuses_credential()
    };
    assert!(refuses(401));
    assert!(refuses(403));
    assert!(!refuses(400));
    assert!(!refuses(402));
    assert!(!refuses(404));
    assert!(!refuses(429));
}

#[test]
fn a_retry_after_waits_as_herald_measures_a_wait() {
    let after = |value| answered(&[SENT, ("Retry-After", value)]).waited();
    assert_eq!(after("120"), Some(SignedDuration::from_secs(120)));
    assert_eq!(after(" 1.5 "), Some(SignedDuration::from_millis(1_500)));
    assert_eq!(
        after("Sun, 08 Nov 2026 22:05:00 GMT"),
        Some(SignedDuration::from_mins(5))
    );
    for unread in ["-1", "NaN", "inf", "soon", "Sun, 08 Nov 2026 21:59:59 GMT"] {
        assert_eq!(after(unread), None, "{unread}");
    }
    assert_eq!(answered(&[]).waited(), None);
    assert_eq!(signed(Duration::MAX), None);
}

fn status(status: u16, headers: &[(&str, &str)]) -> Response {
    Response {
        most: usize::MAX,
        status,
        ..answered(headers)
    }
}

const WAITS: Waits = Waits {
    outage: SignedDuration::from_secs(3),
    limited: SignedDuration::from_secs(9),
};

#[test]
fn a_wait_is_the_one_the_body_names_else_retry_after_else_the_status_s_own() {
    let named = Some(SignedDuration::from_secs(1));
    let limited = status(429, &[("Retry-After", "2")]);
    assert_eq!(limited.wait(WAITS, named), named);
    assert_eq!(
        limited.wait(WAITS, None),
        Some(SignedDuration::from_secs(2))
    );
    assert_eq!(status(429, &[]).wait(WAITS, None), Some(WAITS.limited));
    assert_eq!(status(503, &[]).wait(WAITS, None), Some(WAITS.outage));
    assert_eq!(
        status(400, &[("Retry-After", "2")]).wait(WAITS, named),
        None
    );
}

#[test]
fn trouble_is_a_wait_a_refusal_naming_who_and_what_was_said_or_none() {
    let said = || " Missing Access ".to_owned();
    assert_eq!(
        status(429, &[]).failure(WAITS, None, "Discord", said),
        Some(Sent::RetryAfter(WAITS.limited))
    );
    assert_eq!(
        status(403, &[]).failure(WAITS, None, "Discord", said),
        Some(Sent::Refused(
            "Discord refused it with 403: Missing Access; check what herald's credential is allowed to do there".to_owned()
        ))
    );
    assert_eq!(
        status(404, &[]).failure(WAITS, None, "the inbox", String::new),
        Some(Sent::Refused(
            "the inbox refused it with 404; check the names and ids the config gives".to_owned()
        ))
    );
    assert_eq!(status(204, &[]).failure(WAITS, None, "Discord", said), None);
}

#[test]
fn took_says_what_was_refused_and_any_wait_asked_for() {
    let said = || "slow down".to_owned();
    assert_eq!(status(200, &[]).accepted(None, "Slack", said), Ok(()));
    assert_eq!(
        status(500, &[]).accepted(None, "Slack", String::new),
        Err("Slack refused it with 500".to_owned())
    );
    assert_eq!(
        status(429, &[("Retry-After", "3")]).accepted(None, "Slack", said),
        Err("Slack refused it with 429: slow down, and asked to wait 3s; herald sent more than the platform takes at once".to_owned())
    );
    assert_eq!(
        status(429, &[]).accepted(Some(SignedDuration::from_millis(1_500)), "Slack", said),
        Err("Slack refused it with 429: slow down, and asked to wait 1s 500ms; herald sent more than the platform takes at once".to_owned())
    );
}

#[test]
fn a_wait_until_a_time_is_measured_from_the_answer_s_date() {
    let sent = answered(&[SENT]);
    let at = |text: &str| text.parse::<Timestamp>().unwrap();
    assert_eq!(
        sent.until(at("2026-11-08T22:00:30Z")).and_then(signed),
        Some(SignedDuration::from_secs(30))
    );
    assert_eq!(sent.until(at("2026-11-08T21:00:00Z")), None);
}

#[test]
fn a_request_carries_a_bearer_token_whatever_it_holds() {
    let request = Request::new(Method::Get, SecretText::plain("https://example.org"))
        .bearing(Secret::named("TOKEN", "hunter2"))
        .identified(USER_AGENT);
    assert_eq!(
        request.to_string(),
        format!(
            "GET https://example.org\nAuthorization: Bearer [REDACTED:TOKEN]\nUser-Agent: {USER_AGENT}"
        )
    );
    assert_eq!(
        request
            .headers
            .get("authorization")
            .map(|value| value.expose().to_string()),
        Some("Bearer hunter2".to_owned())
    );
    let unsendable = Request::new(Method::Get, SecretText::plain("https://example.org"))
        .bearing(Secret::named("TOKEN", "tök"));
    assert!(unsendable.unsendable().is_some());
}

#[test]
fn a_dry_run_shows_a_body_in_full_and_a_sealed_one_by_its_length_alone() {
    let request = Request::new(
        Method::Post,
        SecretText::plain("https://discord.com/api/v10/channels/1/messages"),
    )
    .header(
        "Authorization",
        SecretText::plain("Bot ").and_secret(Secret::named("TOKEN", "hunter2")),
    )
    .header("Content-Type", SecretText::plain(herald_core::media::JSON))
    .body(r#"{"content":"hi"}"#);
    assert_eq!(
        request.shown(),
        "POST https://discord.com/api/v10/channels/1/messages\nAuthorization: Bot [REDACTED:TOKEN]\nContent-Type: application/json\n\n{\"content\":\"hi\"}"
    );
    let sealed = request.sealed_body(r#"{"secret":"pat-1"}"#);
    let shown = sealed.shown();
    assert!(shown.ends_with("\n\n«sealed: 18 bytes»"), "{shown}");
    assert!(!shown.contains("pat-1"), "{shown}");
    let bare = Request::new(Method::Get, SecretText::plain("https://example.org"));
    assert_eq!(bare.shown(), "GET https://example.org");
    assert_eq!(bare.shown_body(), None);
}

#[test]
fn a_request_held_to_addresses_or_unsendable_is_not_sent_by_herald_s_connections() {
    let free = Request::new(Method::Get, SecretText::plain("https://example.org/"));
    assert_eq!(free.unsent(), None);
    let mut held = free.clone();
    held.addresses = Some(vec![std::net::IpAddr::from([192, 0, 2, 1])]);
    assert_eq!(
        held.unsent().map(|error| error.to_string()),
        Some(format!(
            "https://example.org/ cannot be sent as it is written: {ADDRESSED}"
        ))
    );
    let mut none = free.clone();
    none.addresses = Some(Vec::new());
    assert_eq!(none.unsent(), none.unsendable());
    let unwritable = free.bearing(Secret::named("TOKEN", "tök"));
    assert_eq!(unwritable.unsent(), unwritable.unsendable());
    assert_eq!(
        unwritable.unsent().map(|error| error.unanswered()),
        Some(UnansweredKind::Unsendable)
    );
}

#[test]
fn a_base_reads_as_its_url_or_as_every_public_address() {
    assert_eq!(
        Base::At("https://discord.com/api").to_string(),
        "https://discord.com/api"
    );
    assert_eq!(Base::Public.to_string(), "every public address");
    let bases = [
        "https://a.example".to_owned(),
        "https://b.example".to_owned(),
    ];
    assert_eq!(
        Base::Among(&bases).to_string(),
        "https://a.example, https://b.example"
    );
    assert_eq!(Base::Among(&bases).bases(), Some(bases.to_vec()));
    assert_eq!(
        Base::At("https://a.example").bases(),
        Some(vec!["https://a.example".to_owned()])
    );
    assert_eq!(Base::Public.bases(), None);
}

#[test]
fn only_a_json_content_type_is_json_whatever_its_parameters() {
    let typed = |value: Option<&str>| {
        Response::new(
            403,
            Headers::received(value.map(|value| ("content-type", value))),
            b"{}".to_vec(),
        )
    };
    assert!(typed(Some("application/json")).is_json());
    assert!(typed(Some(" Application/JSON ; charset=utf-8")).is_json());
    assert!(!typed(Some("text/html; charset=utf-8")).is_json());
    assert!(!typed(Some("application/jsonp")).is_json());
    assert!(!typed(Some("application/activity+json")).is_json());
    assert!(!typed(None).is_json());
}

struct Whole(Option<Vec<u8>>);

impl Http for Whole {
    fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        ready(Ok(Response {
            status: 200,
            headers: Headers::new(),
            body: self.0.clone(),
            most: usize::MAX,
        }))
    }
}

struct Silent;

impl Http for Silent {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        ready(Err(HttpError::new(
            UnansweredKind::TimedOut,
            &request.url,
            "no answer",
        )))
    }
}

#[test]
fn an_answer_is_held_whole_or_is_larger_than_its_request_reads() {
    let asked = || request(Method::Get, SecretText::plain("https://example.org")).at_most(4);
    assert_eq!(
        pollster::block_on(Whole(Some(b"held".to_vec())).answer(asked()))
            .map(|answer| answer.whole().to_vec()),
        Ok(b"held".to_vec())
    );
    let larger = pollster::block_on(Whole(None).answer(asked())).unwrap_err();
    assert_eq!(
        larger,
        Unread::Larger {
            most: 4,
            status: 200
        }
    );
    assert_eq!(larger.to_string(), "the response is larger than 4 bytes");
    assert!(!larger.unsent());
    let silent = pollster::block_on(Silent.answer(asked())).unwrap_err();
    assert_eq!(
        silent.to_string(),
        "https://example.org did not answer in time: no answer"
    );
    assert!(!silent.unsent());
    let refused = Unread::from(HttpError::new(
        UnansweredKind::Refused,
        &SecretText::plain("https://example.org"),
        "not here",
    ));
    assert!(refused.unsent());
}
