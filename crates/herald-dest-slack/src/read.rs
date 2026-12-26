use herald_ports::Answered as _;
use lunarlight_http::Response;
use serde_json::Value;

/// The most of an answer that is not JSON a refusal quotes.
const QUOTED: usize = 200;

/// The JSON `response` holds, or null where it holds none.
pub(crate) fn json(response: &Response) -> Value {
    serde_json::from_slice(response.whole()).unwrap_or(Value::Null)
}

/// `said` trimmed, and cut to the most of an answer a refusal quotes.
pub(crate) fn quoted(said: &str) -> String {
    said.trim().chars().take(QUOTED).collect()
}

pub(crate) fn text<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value.get(field).and_then(Value::as_str)
}
