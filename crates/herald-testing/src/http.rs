//! An `Http` answering each request with the next scripted answer.

use std::collections::VecDeque;
use std::sync::Mutex;

use lunarlight_http::{Http, HttpError, Request, Response, UnansweredKind, percent};
use lunarlight_secret::SecretText;
use serde_json::Value;

use crate::lock;

/// `pairs` written as a form posts them: each name and value as
/// `application/x-www-form-urlencoded` writes it, joined by `&`.
#[must_use]
pub fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| {
            format!(
                "{}={}",
                percent::form(name.as_bytes()),
                percent::form(value.as_bytes())
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// An `Http` answering each request with the next scripted response, and
/// keeping each request; a request past the last answer times out, as
/// [`UNSCRIPTED`] says.
#[derive(Debug)]
pub struct ScriptedHttp {
    answers: Mutex<VecDeque<Response>>,
    requests: Mutex<Vec<Request>>,
}

impl ScriptedHttp {
    /// An `Http` answering with `answers`, in order.
    #[must_use]
    pub fn new(answers: Vec<Response>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// Each request's URL and `If-None-Match`, in order.
    #[must_use]
    pub fn asked(&self) -> Vec<(String, Option<String>)> {
        lock(&self.requests)
            .iter()
            .map(|request| {
                let etag = request
                    .headers
                    .iter()
                    .find(|(name, _)| name == "If-None-Match")
                    .map(|(_, value)| value.redacted());
                (request.url.redacted(), etag)
            })
            .collect()
    }

    /// Each request, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<Request> {
        lock(&self.requests).clone()
    }

    /// Each request's method and path, read as [`crate::path_of`] reads
    /// its URL, in order.
    #[must_use]
    pub fn called(&self) -> Vec<(&'static str, String)> {
        lock(&self.requests)
            .iter()
            .map(|request| {
                (
                    request.method.as_str(),
                    crate::path_of(&request.url.redacted()),
                )
            })
            .collect()
    }

    /// Each request's body, read as JSON, in order; one that is not JSON
    /// reads as `null`.
    #[must_use]
    pub fn bodies(&self) -> Vec<Value> {
        self.requests()
            .iter()
            .map(|request| serde_json::from_slice(&request.body).unwrap_or(Value::Null))
            .collect()
    }
}

/// Why a request past the last scripted answer timed out.
pub const UNSCRIPTED: &str = "no answer is scripted";

/// `request`'s timing out, as a fake that has no answer for it says.
#[must_use]
pub fn timed_out(request: &Request) -> HttpError {
    HttpError::new(UnansweredKind::TimedOut, &request.url, UNSCRIPTED)
}

/// What a [`ScriptedHttp`] past its last answer says of a request to `url`.
#[must_use]
pub fn unscripted(url: &str) -> HttpError {
    HttpError::new(
        UnansweredKind::TimedOut,
        &SecretText::plain(url),
        UNSCRIPTED,
    )
}

/// Where a scripted failure was asked to go.
pub const ELSEWHERE: &str = "https://elsewhere.example";

/// A request to [`ELSEWHERE`] that came to no answer, as `kind` says.
#[must_use]
pub fn unanswered(kind: UnansweredKind) -> HttpError {
    HttpError::new(kind, &SecretText::plain(ELSEWHERE), UNSCRIPTED)
}

/// A request to [`ELSEWHERE`] that timed out.
#[must_use]
pub fn late() -> HttpError {
    unanswered(UnansweredKind::TimedOut)
}

impl Http for ScriptedHttp {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let late = timed_out(&request);
        lock(&self.requests).push(request);
        lock(&self.answers).pop_front().ok_or(late)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::{Headers, Method};
    use lunarlight_secret::SecretText;

    use super::*;

    #[test]
    fn a_form_writes_each_name_and_value_as_a_form_posts_them() {
        assert_eq!(form(&[("a b", "c&d"), ("e", "/")]), "a+b=c%26d&e=%2F");
    }

    #[test]
    fn a_scripted_http_answers_in_order_keeps_each_request_and_then_times_out() {
        let http = ScriptedHttp::new(vec![Response {
            most: usize::MAX,
            status: 200,
            headers: Headers::new(),
            body: Some(b"{}".to_vec()),
        }]);
        let first = Request::new(Method::Post, SecretText::plain("https://a.example/x"))
            .conditional(Some("\"e\""), None);
        let first = Request {
            body: br#"{"a":1}"#.to_vec(),
            ..first
        };
        let second = Request::new(Method::Get, SecretText::plain("https://a.example/y"));
        assert_eq!(pollster::block_on(http.send(first)).unwrap().status, 200);
        assert_eq!(
            pollster::block_on(http.send(second.clone())),
            Err(timed_out(&second))
        );
        assert_eq!(
            http.asked(),
            [
                ("https://a.example/x".to_owned(), Some("\"e\"".to_owned())),
                ("https://a.example/y".to_owned(), None)
            ]
        );
        assert_eq!(
            http.called(),
            [("POST", "/x".to_owned()), ("GET", "/y".to_owned())]
        );
        assert_eq!(http.requests().len(), 2);
        assert_eq!(
            http.requests()[1].url.expose().as_str(),
            "https://a.example/y"
        );
        assert_eq!(http.bodies(), [serde_json::json!({"a": 1}), Value::Null]);
    }
}
