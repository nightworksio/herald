use super::*;

#[test]
fn a_wiped_answer_holds_nothing_of_its_body() {
    let mut answer = Response {
        status: 200,
        headers: Vec::new(),
        body: b"held".to_vec(),
    };
    answer.wipe();
    assert_eq!(answer.body, b"");
}

#[test]
fn a_request_reads_no_more_than_its_cap_its_ask_and_the_ceiling() {
    let request = || Request::new(Method::Get, SecretText::plain("https://example.org"));
    assert_eq!(request().most, Outbound::BODY_MOST);
    assert_eq!(request().at_most(usize::MAX).most, Outbound::BODY_MOST);
    assert_eq!(request().at_most(10).most, 10);
    assert_eq!(request().within(Outbound::BODY).most, Outbound::BODY);
    assert_eq!(request().at_most(10).within(20).most, 10);
    assert_eq!(request().at_most(20).within(10).most, 10);
}

#[test]
fn only_a_get_or_a_request_said_repeatable_repeats() {
    let request = |method| Request::new(method, SecretText::plain("https://example.org"));
    assert!(request(Method::Get).repeats());
    for method in [Method::Post, Method::Put, Method::Patch, Method::Delete] {
        assert!(!request(method).repeats(), "{method:?}");
        assert!(request(method).repeatable().repeats(), "{method:?}");
    }
}

#[test]
fn a_request_asks_for_the_type_it_accepts() {
    let request = Request::new(Method::Get, SecretText::plain("https://example.org"))
        .accepting("application/json");
    let held: Vec<(&str, String)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.redacted()))
        .collect();
    assert_eq!(held, [("Accept", "application/json".to_owned())]);
}

#[test]
fn a_replaced_header_is_held_once_whatever_its_case() {
    let request = Request::new(Method::Get, SecretText::plain("https://example.org"))
        .header("accept", SecretText::plain("a"))
        .header("X-Kept", SecretText::plain("k"))
        .accepting("b")
        .replacing("Accept", SecretText::plain("c"));
    let held: Vec<(&str, String)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.redacted()))
        .collect();
    assert_eq!(
        held,
        [("X-Kept", "k".to_owned()), ("Accept", "c".to_owned())]
    );
}

fn answered(headers: &[(&str, &str)]) -> Response {
    Response {
        status: 429,
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        body: Vec::new(),
    }
}

const SENT: (&str, &str) = ("Date", "Sun, 08 Nov 2026 22:00:00 GMT");

#[test]
fn only_401_and_403_refuse_a_credential() {
    let refuses = |status| {
        Response {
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
fn retry_after_names_seconds_or_a_date_measured_from_the_answer_s_own() {
    let after = |value| answered(&[SENT, ("Retry-After", value)]).retry_after();
    assert_eq!(after("120"), Some(SignedDuration::from_secs(120)));
    assert_eq!(after(" 1.5 "), Some(SignedDuration::from_millis(1_500)));
    assert_eq!(after("0"), Some(SignedDuration::ZERO));
    assert_eq!(
        after("Sun, 08 Nov 2026 22:05:00 GMT"),
        Some(SignedDuration::from_mins(5))
    );
    for unread in ["-1", "NaN", "inf", "soon", "Sun, 08 Nov 2026 21:59:59 GMT"] {
        assert_eq!(after(unread), None, "{unread}");
    }
    assert_eq!(answered(&[]).retry_after(), None);
    let undated = answered(&[("retry-after", "Sun, 08 Nov 2026 22:05:00 GMT")]);
    assert_eq!(undated.retry_after(), None);
    assert_eq!(
        answered(&[("retry-after", "7")]).retry_after(),
        Some(SignedDuration::from_secs(7))
    );
}

fn status(status: u16, headers: &[(&str, &str)]) -> Response {
    Response {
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
    assert_eq!(sent.date(), Some(at("2026-11-08T22:00:00Z")));
    assert_eq!(
        sent.until(at("2026-11-08T22:00:30Z")),
        Some(SignedDuration::from_secs(30))
    );
    assert_eq!(
        sent.until(at("2026-11-08T22:00:00Z")),
        Some(SignedDuration::ZERO)
    );
    assert_eq!(sent.until(at("2026-11-08T21:00:00Z")), None);
    assert_eq!(answered(&[]).until(at("2026-11-08T22:00:30Z")), None);
    assert_eq!(answered(&[("Date", "yesterday")]).date(), None);
}

#[test]
fn each_method_is_spelled_as_http_spells_it() {
    let methods = [
        Method::Get,
        Method::Post,
        Method::Put,
        Method::Patch,
        Method::Delete,
    ];
    let names: Vec<&str> = methods.iter().map(|method| method.as_str()).collect();
    assert_eq!(names, ["GET", "POST", "PUT", "PATCH", "DELETE"]);
}

#[test]
fn a_request_displays_with_its_secrets_redacted() {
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
        request.with_body().to_string(),
        "POST https://discord.com/api/v10/channels/1/messages\nAuthorization: Bot [REDACTED:TOKEN]\nContent-Type: application/json\n\n{\"content\":\"hi\"}"
    );
    assert_eq!(
        request.to_string(),
        "POST https://discord.com/api/v10/channels/1/messages\nAuthorization: Bot [REDACTED:TOKEN]\nContent-Type: application/json\n\n16 bytes"
    );
}

#[test]
fn a_request_carries_a_bearer_token_and_herald_s_user_agent() {
    let request = Request::new(Method::Get, SecretText::plain("https://example.org"))
        .bearer(Secret::named("TOKEN", "hunter2"))
        .identified();
    assert_eq!(
        request.to_string(),
        format!(
            "GET https://example.org\nAuthorization: Bearer [REDACTED:TOKEN]\nUser-Agent: {USER_AGENT}"
        )
    );
    assert_eq!(request.headers[0].1.expose().as_str(), "Bearer hunter2");
}

#[test]
fn a_sealed_body_is_sent_as_it_is_and_shown_by_its_length_alone() {
    let request = Request::new(Method::Post, SecretText::plain("https://hub.example/auth"))
        .header(
            "Authorization",
            SecretText::plain("Bearer ").and_secret(Secret::named("HUB", "pat-1")),
        )
        .sealed_body(r#"{"secret":"pat-1"}"#);
    assert_eq!(request.body, br#"{"secret":"pat-1"}"#);
    assert!(request.sealed);
    let shown = [
        request.to_string(),
        request.with_body().to_string(),
        format!("{request:?}"),
    ];
    for shown in &shown {
        assert!(!shown.contains("pat-1"), "{shown}");
    }
    assert!(shown[1].ends_with("«sealed: 18 bytes»"), "{}", shown[1]);
    assert!(shown[2].contains("18 bytes"), "{}", shown[2]);
    assert!(!Request::new(Method::Get, SecretText::plain("https://example.org")).sealed);
}

#[test]
fn a_request_without_a_body_displays_no_blank_line() {
    let request = Request::new(Method::Get, SecretText::plain("https://example.org"));
    assert_eq!(request.to_string(), "GET https://example.org");
    assert_eq!(request.with_body().to_string(), "GET https://example.org");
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
fn a_response_finds_its_headers_without_regard_to_case() {
    let response = Response {
        status: 200,
        headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
        body: Vec::new(),
    };
    assert_eq!(response.header("content-type"), Some("application/json"));
    assert_eq!(response.header("etag"), None);
}

#[test]
fn only_a_json_content_type_is_json_whatever_its_parameters() {
    let typed = |value: Option<&str>| Response {
        status: 403,
        headers: value
            .map(|value| vec![("content-type".to_owned(), value.to_owned())])
            .unwrap_or_default(),
        body: b"{}".to_vec(),
    };
    assert!(typed(Some("application/json")).is_json());
    assert!(typed(Some(" Application/JSON ; charset=utf-8")).is_json());
    assert!(!typed(Some("text/html; charset=utf-8")).is_json());
    assert!(!typed(Some("application/jsonp")).is_json());
    assert!(!typed(None).is_json());
}

#[test]
fn only_a_2xx_status_succeeded() {
    let response = |status| Response {
        status,
        headers: Vec::new(),
        body: Vec::new(),
    };
    assert!(!response(199).succeeded());
    assert!(response(200).succeeded());
    assert!(response(299).succeeded());
    assert!(!response(300).succeeded());
}

#[test]
fn an_unsendable_request_reads_as_its_cause_and_never_left() {
    let unsendable = HttpError::Unsendable {
        reason: "a header value ends in a space".to_owned(),
    };
    assert_eq!(
        unsendable.to_string(),
        "the request cannot be sent as it is written: a header value ends in a space"
    );
    assert!(unsendable.unsent());
}

#[test]
fn every_http_error_reads_as_a_sentence() {
    assert_eq!(
        HttpError::Refused {
            url: "http://10.0.0.1".to_owned()
        }
        .to_string(),
        "http://10.0.0.1 is not a host this destination may reach"
    );
    assert_eq!(
        HttpError::unreachable("dns").to_string(),
        "the host could not be reached: dns"
    );
    assert_eq!(
        HttpError::TimedOut.to_string(),
        "the host did not answer in time"
    );
    let unconnected = HttpError::Unconnected {
        reason: "connection refused".to_owned(),
    };
    assert_eq!(
        unconnected.to_string(),
        "the host could not be reached: connection refused"
    );
    assert!(unconnected.unsent());
    assert!(HttpError::Refused { url: String::new() }.unsent());
    assert!(!HttpError::unreachable("reset").unsent());
    assert!(!HttpError::TimedOut.unsent());
    let larger = HttpError::Larger {
        most: 4,
        status: 200,
    };
    assert_eq!(larger.to_string(), "the response is larger than 4 bytes");
    assert!(!larger.unsent());
}

#[test]
fn a_secret_no_header_carries_leaves_the_request_unsendable_naming_it_alone() {
    let carrying = |value: &str| {
        Request::new(Method::Get, SecretText::plain("https://example.org"))
            .identified()
            .bearer(Secret::named("FORGE_TOKEN", value))
            .unsendable()
    };
    let refused = |held: &str| {
        Some(HttpError::Unsendable {
            reason: format!("the secret FORGE_TOKEN holds {held}"),
        })
    };
    assert_eq!(carrying("tok en"), None);
    assert_eq!(carrying("tok\ten"), None);
    assert_eq!(carrying(""), None);
    assert_eq!(carrying("token "), refused("a space or a tab at an end"));
    assert_eq!(carrying("\ttoken"), refused("a space or a tab at an end"));
    assert_eq!(carrying("tok\u{7}en"), refused("a control character"));
    assert_eq!(carrying("tok\r\nen"), refused("a control character"));
    assert_eq!(carrying("tök"), refused("a character past ASCII"));
    let said = carrying("tök").unwrap().to_string();
    assert_eq!(
        said,
        "the request cannot be sent as it is written: the secret FORGE_TOKEN holds a character past ASCII"
    );
    assert!(!said.contains("tök"));
    assert!(carrying("tök").is_some_and(|refused| refused.unsent()));
    let plain = Request::new(Method::Get, SecretText::plain("https://example.org"))
        .header("X-Reason", SecretText::plain("één "))
        .header(
            "X-Token",
            SecretText::plain("ok ").and_secret(Secret::named("KEY", "k")),
        );
    assert_eq!(plain.unsendable(), None);
}

#[test]
fn a_validator_a_header_cannot_carry_is_not_echoed_so_the_request_asks_without_it() {
    let echoed = |etag: Option<&str>, modified: Option<&str>| {
        Request::new(Method::Get, SecretText::plain("https://example.org"))
            .conditional(etag, modified)
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
            .collect::<Vec<_>>()
    };
    let date = "Wed, 21 Oct 2015 07:28:00 GMT";
    assert_eq!(
        echoed(Some("W/\"e\""), Some(date)),
        [
            "If-None-Match: W/\"e\"".to_owned(),
            format!("If-Modified-Since: {date}")
        ]
    );
    assert_eq!(
        echoed(Some("\"\u{fffd}\""), Some(date)),
        [format!("If-Modified-Since: {date}")]
    );
    assert_eq!(
        echoed(Some("\"é\""), Some("Wed, 21 Oct 2015 07:28:00 GMT\u{fffd}")),
        Vec::<String>::new()
    );
    assert_eq!(echoed(None, None), Vec::<String>::new());
}
