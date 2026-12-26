use herald_ports::Answered as _;
use jiff::SignedDuration;
use lunarlight_http::Response;
use serde_json::Value;

/// What is said when the homeserver names no account for the token.
pub(crate) const UNNAMED: &str = "the homeserver did not say which account the token is";

/// The JSON `response` holds, or null where it holds none.
pub(crate) fn json(response: &Response) -> Value {
    serde_json::from_slice(response.whole()).unwrap_or(Value::Null)
}

pub(crate) fn text<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value.get(field).and_then(Value::as_str)
}

/// What the homeserver said in `body`: its error's code and text.
pub(crate) fn error_text(body: &Value) -> String {
    [text(body, "errcode"), text(body, "error")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The wait a `429`'s body names, in milliseconds.
pub(crate) fn waited(body: &Value) -> Option<SignedDuration> {
    body.get("retry_after_ms")
        .and_then(Value::as_u64)
        .and_then(|millis| i64::try_from(millis).ok())
        .map(SignedDuration::from_millis)
}
