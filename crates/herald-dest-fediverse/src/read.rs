use herald_chat::sent;
use herald_core::{Facts, Sent, Waits};
use herald_ports::Answered as _;
use lunarlight_chat::Target;
use lunarlight_http::Response;
use serde_json::Value;

/// What is said when the server names no account for the token.
pub(crate) const UNNAMED: &str = "Mastodon did not say which account the token is";

pub(crate) fn text(value: &Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(ToOwned::to_owned)
}

/// The JSON `response` holds, or null where it holds none.
pub(crate) fn json(response: &Response) -> Value {
    serde_json::from_slice(response.whole()).unwrap_or(Value::Null)
}

/// What the server's `response` to a status posted or edited through
/// `target` says landed. The id and the page it gives are kept as it writes
/// them, so a status it took is never read as refused for how its id is
/// shaped.
pub(crate) fn read(target: &Target, response: &Response, waits: Waits) -> Sent {
    if let Err(refused) = target.read(response) {
        return sent(Err(refused), waits);
    }
    let body = json(response);
    text(&body, "id").map_or_else(
        || Sent::Refused("Mastodon's answer holds no id".to_owned()),
        |id| {
            Sent::Landed(Facts {
                message: Some(id),
                thread: None,
                permalink: text(&body, "url"),
            })
        },
    )
}
