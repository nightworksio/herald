use herald_ports::Answered as _;
use jiff::SignedDuration;
use lunarlight_http::Response;
use serde_json::Value;

/// The id `field` of `value` holds, where it holds one that is not empty.
pub(crate) fn id<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
}

/// The JSON `response` holds, or null where it holds none.
pub(crate) fn json(response: &Response) -> Value {
    serde_json::from_slice(response.whole()).unwrap_or(Value::Null)
}

/// The wait a `429`'s body names, in seconds.
pub(crate) fn waited(body: &Value) -> Option<SignedDuration> {
    body.get("retry_after")
        .and_then(Value::as_f64)
        .and_then(|seconds| SignedDuration::try_from_secs_f64(seconds).ok())
        .filter(|wait| !wait.is_negative())
}

/// What Discord said in `body`: its error's code and message.
pub(crate) fn error_text(body: &Value) -> String {
    let code = body.get("code").map(Value::to_string).unwrap_or_default();
    let message = body
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_default();
    format!("{code} {message}")
}
