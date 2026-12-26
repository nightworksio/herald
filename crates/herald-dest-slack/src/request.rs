use herald_core::itself::USER_AGENT;
use herald_core::{ActLine, Declined, unreserved};
use herald_kinds::Telling;
use herald_ports::{Asking as _, Credential};
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use serde_json::{Map, Value, json};

use crate::slack::{SLACK, Slack};
use crate::web_api::{CHAT_POST_MESSAGE, WebMethod};

/// Why Slack cannot take a step.
pub(crate) const fn cannot(what: &'static str) -> Declined {
    Declined::Cannot {
        platform: SLACK,
        what,
    }
}

/// Why an incoming webhook cannot take a step.
pub(crate) const fn webhook_cannot(what: &'static str) -> Declined {
    Declined::WebhookCannot {
        platform: SLACK,
        what,
    }
}

/// A request to Slack, sent as the bot where `slack` posts as one.
fn sent(method: Method, url: SecretText, slack: &Slack) -> Request {
    let request = Request::new(method, url).identified(USER_AGENT);
    match &slack.credential {
        Credential::Bot(token) => request.bearing(token.clone()),
        Credential::Webhook(_) => request,
    }
}

/// A call of the Web API method `method`, with `query` already encoded.
pub(crate) fn get(slack: &Slack, method: WebMethod, query: &str) -> Request {
    let name = method.name();
    let team = slack
        .team
        .as_deref()
        .map(|team| format!("team_id={}", unreserved(team)));
    let query = [Some(query), team.as_deref()]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("&");
    let url = if query.is_empty() {
        format!("{}/{name}", slack.api)
    } else {
        format!("{}/{name}?{query}", slack.api)
    };
    sent(method.call.method, SecretText::plain(url), slack)
}

pub(crate) fn posted_json(slack: &Slack, url: SecretText, body: &Value) -> Request {
    json_sent(Method::Post, url, slack, body)
}

fn json_sent(method: Method, url: SecretText, slack: &Slack, body: &Value) -> Request {
    sent(method, url, slack)
        .header(
            "Content-Type",
            SecretText::plain("application/json; charset=utf-8"),
        )
        .body(body.to_string())
}

/// A call of the Web API method `method` with the JSON `body`.
pub(crate) fn call(slack: &Slack, method: WebMethod, body: &Value) -> Request {
    let mut body = body.clone();
    if let (Some(team), Value::Object(fields)) = (&slack.team, &mut body) {
        fields.insert("team_id".to_owned(), Value::String(team.clone()));
    }
    json_sent(
        method.call.method,
        SecretText::plain(format!("{}/{}", slack.api, method.name())),
        slack,
        &body,
    )
}

/// Whether `user` is written as a Slack user id, so it can be mentioned.
pub(crate) fn user_id(user: &str) -> bool {
    user.strip_prefix(['U', 'W']).is_some_and(|rest| {
        rest.len() >= 2
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    })
}

/// The route's channel, which a bot needs.
pub(crate) fn channel(slack: &Slack) -> Result<&str, Declined> {
    slack
        .route
        .channel
        .as_deref()
        .filter(|channel| !channel.is_empty())
        .ok_or(Declined::NoChannel { platform: SLACK })
}

/// The request posting the line `telling` tells as a reply in its post's
/// thread, also sent to the channel where its line says `channel`, where
/// the route posts as a bot to a channel (ADR-0108).
pub(crate) fn told(slack: &Slack, telling: &Telling<'_>) -> Option<Request> {
    let Credential::Bot(_) = &slack.credential else {
        return None;
    };
    let broadcast = match telling.line {
        ActLine::Thread => false,
        ActLine::Channel => true,
        ActLine::Reply | ActLine::None => return None,
    };
    let mut body = Map::new();
    body.insert("channel".to_owned(), json!(channel(slack).ok()?));
    body.insert("thread_ts".to_owned(), json!(telling.post));
    body.insert("text".to_owned(), json!(telling.text.body()));
    body.extend(broadcast.then(|| ("reply_broadcast".to_owned(), json!(true))));
    Some(call(slack, CHAT_POST_MESSAGE, &Value::Object(body)))
}
