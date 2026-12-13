use std::future::{Future, ready};
use std::sync::Mutex;

use herald_ports::{Method, Request, SecretText};
use pollster::block_on;

use super::*;
use crate::Unbridged;

fn url() -> lunarlight_secret::SecretText {
    lunarlight_secret::SecretText::plain("https://example.org/a")
}

fn unanswered(kind: UnansweredKind, reason: &str) -> lunarlight_http::HttpError {
    lunarlight_http::HttpError::new(kind, &url(), reason)
}

fn errors() -> [(HttpError, lunarlight_http::HttpError); 4] {
    [
        (
            HttpError::Refused {
                url: "https://example.org/a".to_owned(),
            },
            unanswered(UnansweredKind::Refused, UNREACHABLE),
        ),
        (
            HttpError::Unreachable {
                reason: "reset".to_owned(),
            },
            unanswered(UnansweredKind::Broken, "reset"),
        ),
        (
            HttpError::Unconnected {
                reason: "refused".to_owned(),
            },
            unanswered(UnansweredKind::Unconnected, "refused"),
        ),
        (
            HttpError::TimedOut,
            unanswered(UnansweredKind::TimedOut, LATE),
        ),
    ]
}

#[test]
fn each_error_crosses_either_way_as_how_far_its_request_got() {
    for (heralds, lunarlights) in errors() {
        assert_eq!(
            outcome_to_lunarlight(Err(heralds.clone()), &url()),
            Err(lunarlights.clone())
        );
        assert_eq!(error_to_herald(&lunarlights), heralds);
    }
}

#[test]
fn a_response_larger_than_its_request_reads_keeps_its_status_either_way() {
    let headless =
        lunarlight_http::Response::new(503, lunarlight_http::Headers::new(), "long").within(3);
    assert_eq!(
        outcome_to_herald(Ok(headless.clone()), 3),
        Err(larger_than(3, 503))
    );
    assert_eq!(
        outcome_to_lunarlight(Err(larger_than(3, 503)), &url()),
        Ok(headless)
    );
}

fn larger_than(most: usize, status: u16) -> HttpError {
    HttpError::Larger { most, status }
}

#[test]
fn a_whole_response_crosses_to_herald_its_headers_as_their_values() {
    let response = lunarlight_http::Response::new(
        201,
        lunarlight_http::Headers::received([("Retry-After", "5"), ("Set-Cookie", "a=b")]),
        "made",
    );
    assert_eq!(
        outcome_to_herald(Ok(response), 10),
        Ok(Response {
            status: 201,
            headers: vec![
                ("Retry-After".to_owned(), "5".to_owned()),
                ("Set-Cookie".to_owned(), "a=b".to_owned()),
            ],
            body: b"made".to_vec(),
        })
    );
    assert_eq!(
        outcome_to_herald(Err(unanswered(UnansweredKind::TimedOut, LATE)), 10),
        Err(HttpError::TimedOut)
    );
}

struct Lunarlights {
    seen: Mutex<Vec<lunarlight_http::Request>>,
    answer: fn() -> Result<lunarlight_http::Response, lunarlight_http::HttpError>,
}

impl lunarlight_http::Http for Lunarlights {
    fn send(
        &self,
        request: lunarlight_http::Request,
    ) -> impl Future<Output = Result<lunarlight_http::Response, lunarlight_http::HttpError>> + Send
    {
        if let Some(refused) = request.unsendable() {
            return ready(Err(refused));
        }
        let most = request.most;
        self.seen.lock().unwrap().push(request);
        ready((self.answer)().map(|response| response.within(most)))
    }
}

struct Heralds {
    seen: Mutex<Vec<Request>>,
    answer: Result<Response, HttpError>,
}

impl Heralds {
    fn answering(answer: Result<Response, HttpError>) -> Lunarlight<Self> {
        Lunarlight(Self {
            seen: Mutex::default(),
            answer,
        })
    }
}

impl Http for Heralds {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.seen.lock().unwrap().push(request);
        ready(self.answer.clone())
    }
}

fn sent(
    client: &Lunarlight<Heralds>,
    method: lunarlight_http::Method,
) -> Result<lunarlight_http::Response, lunarlight_http::HttpError> {
    block_on(lunarlight_http::Http::send(
        client,
        lunarlight_http::Request::new(method, url()),
    ))
}

fn request() -> Request {
    Request::new(Method::Get, SecretText::plain("https://example.org/a")).at_most(3)
}

#[test]
fn a_lunarlight_client_sends_herald_s_request_and_answers_as_herald_s_client() {
    let client = Herald(Lunarlights {
        seen: Mutex::default(),
        answer: || {
            Ok(lunarlight_http::Response::new(
                200,
                lunarlight_http::Headers::new(),
                "long",
            ))
        },
    });
    assert_eq!(block_on(client.send(request())), Err(larger_than(3, 200)));
    let seen = client.0.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].url.expose().as_str(), "https://example.org/a");
    assert_eq!(seen[0].most, 3);
}

#[test]
fn a_request_with_an_expiring_secret_is_sent_by_a_lunarlight_client_without_its_expiry() {
    let client = Herald(Lunarlights {
        seen: Mutex::default(),
        answer: || Err(unanswered(UnansweredKind::TimedOut, LATE)),
    });
    let expiring = herald_ports::Secret::expiring(
        "MINTED",
        "ghs_1",
        jiff::Timestamp::from_second(1_800_000_000).unwrap(),
    );
    let request = request().header("Authorization", SecretText::default().then_secret(expiring));
    assert_eq!(block_on(client.send(request)), Err(HttpError::TimedOut));
    let seen = client.0.seen.lock().unwrap();
    assert_eq!(
        seen[0].headers.get("Authorization"),
        Some(
            &lunarlight_secret::SecretText::default()
                .then_secret(lunarlight_secret::Secret::named("MINTED", "ghs_1"))
        )
    );
}

#[test]
fn a_herald_client_sends_lunarlight_s_request_and_answers_as_lunarlight_s_client() {
    let client = Heralds::answering(Ok(Response {
        status: 204,
        headers: vec![("ETag".to_owned(), "\"1\"".to_owned())],
        body: Vec::new(),
    }));
    let answered = sent(&client, lunarlight_http::Method::Get).unwrap();
    assert_eq!(answered.status, 204);
    assert_eq!(answered.body, Some(Vec::new()));
    assert_eq!(
        answered
            .headers
            .get("etag")
            .map(|value| value.expose().to_string()),
        Some("\"1\"".to_owned())
    );
    assert_eq!(client.0.seen.lock().unwrap()[0].method, Method::Get);
    for (heralds, lunarlights) in errors() {
        let failing = Heralds::answering(Err(heralds));
        assert_eq!(
            sent(&failing, lunarlight_http::Method::Get),
            Err(lunarlights)
        );
    }
}

#[test]
fn a_herald_response_too_large_reaches_lunarlight_with_its_status_and_without_its_body() {
    let client = Heralds::answering(Err(larger_than(3, 429)));
    let answered = sent(&client, lunarlight_http::Method::Get).unwrap();
    assert_eq!(answered.status, 429);
    assert_eq!(answered.body, None);
}

#[test]
fn a_request_herald_cannot_hold_is_not_sent_by_its_client() {
    let client = Heralds::answering(Err(HttpError::TimedOut));
    let error = sent(&client, lunarlight_http::Method::Head).unwrap_err();
    assert_eq!(error.unanswered(), UnansweredKind::Refused);
    assert_eq!(error.reason(), format!("{UNSENDABLE}: {}", Unbridged::Head));
    assert!(client.0.seen.lock().unwrap().is_empty());
}

#[test]
fn a_request_lunarlight_would_not_send_is_refused_by_either_client_before_it_is_sent() {
    let client = Heralds::answering(Err(HttpError::TimedOut));
    let split = lunarlight_http::Request::new(lunarlight_http::Method::Get, url())
        .header("X-Split", lunarlight_secret::SecretText::plain("a\r\nb"));
    let error = block_on(lunarlight_http::Http::send(&client, split)).unwrap_err();
    assert_eq!(error.unanswered(), UnansweredKind::Unsendable);
    assert!(client.0.seen.lock().unwrap().is_empty());
    let lunarlight = Herald(Lunarlights {
        seen: Mutex::default(),
        answer: || Err(unanswered(UnansweredKind::TimedOut, LATE)),
    });
    let split = request().header("X-Split", SecretText::plain("a\r\nb"));
    assert!(block_on(lunarlight.send(split)).is_err());
    assert!(lunarlight.0.seen.lock().unwrap().is_empty());
}

#[test]
fn an_unsendable_request_crosses_either_way_as_unsendable_and_names_its_cause() {
    let heralds = HttpError::Unsendable {
        reason: "a header value ends in a space".to_owned(),
    };
    let lunarlights = unanswered(UnansweredKind::Unsendable, "a header value ends in a space");
    assert_eq!(
        outcome_to_lunarlight(Err(heralds.clone()), &url()),
        Err(lunarlights.clone())
    );
    assert_eq!(error_to_herald(&lunarlights), heralds);
    let lunarlight = Herald(Lunarlights {
        seen: Mutex::default(),
        answer: || Err(unanswered(UnansweredKind::TimedOut, LATE)),
    });
    let split = request().header("X-Split", SecretText::plain("a\r\nb"));
    let Err(unsendable @ HttpError::Unsendable { .. }) = block_on(lunarlight.send(split)) else {
        panic!("a request no client sends was not refused as unsendable");
    };
    assert!(
        unsendable
            .to_string()
            .starts_with("the request cannot be sent as it is written: "),
        "{unsendable}"
    );
    assert!(unsendable.unsent());
}
