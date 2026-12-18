use herald_core::itself::USER_AGENT;
use herald_core::{
    ActLine, Announcement, Declined, Entry, NO_PART, Phrase, Step, Subscribe, safe_url, unreserved,
};
use herald_kinds::Telling;
use herald_ports::{Asking as _, Credential};
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use serde_json::{Map, Value, json};

use crate::interact::{acts_block, subscribe_block};
use crate::slack::{SLACK, Slack};
use crate::web_api::{CHAT_DELETE, CHAT_POST_MESSAGE, CHAT_UPDATE, PINS_ADD, PINS_LIST, WebMethod};

/// The type of the metadata event herald's posts carry their markers in
/// (ADR-0011).
pub(crate) const EVENT: &str = "herald_announcement";
/// The field of the metadata's payload carrying the route's marker.
pub(crate) const ROUTE: &str = "route";
/// The field of the metadata's payload carrying the announcement's marker.
pub(crate) const MARKER: &str = "marker";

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
pub(crate) fn sent(method: Method, url: SecretText, slack: &Slack) -> Request {
    authorised(Request::new(method, url), slack)
}

fn authorised(request: Request, slack: &Slack) -> Request {
    let request = request.identified(USER_AGENT);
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

/// `url` as a link `mrkdwn` reads whole: made safe, with `&` escaped.
fn link(url: &str) -> String {
    format!("<{}>", safe_url(url).replace('&', "&amp;"))
}

fn section(text: &str) -> Value {
    json!({ "type": "section", "text": { "type": "mrkdwn", "text": text } })
}

fn announcement_body(
    slack: &Slack,
    announcement: &Announcement,
    subscribe: Option<&Subscribe>,
) -> Value {
    let first = announcement
        .parts
        .first()
        .map(herald_core::Text::body)
        .filter(|text| !text.is_empty());
    let link = announcement.link.as_deref().map(link);
    let mentions = mentioning(&announcement.mentioned);
    let mut blocks = vec![json!({
        "type": "header",
        "text": { "type": "plain_text", "text": announcement.title.plain(), "emoji": true },
    })];
    let mut fallback = vec![
        announcement
            .title
            .shown(crate::slack::MARKUP)
            .into_parts()
            .0,
    ];
    for text in first
        .map(ToOwned::to_owned)
        .into_iter()
        .chain(link)
        .chain(mentions)
    {
        blocks.push(section(&text));
        fallback.push(text);
    }
    if subscribe.is_some_and(|subscribe| subscribe.button) {
        blocks.push(subscribe_block(
            &announcement.project,
            slack.wording.text(Phrase::SubscribeButton),
        ));
    }
    if let Some(acts) = &announcement.acts {
        blocks.push(acts_block(acts, &slack.wording));
    }
    json!({
        "text": fallback.join("\n\n"),
        "blocks": blocks,
        "unfurl_links": false,
        "unfurl_media": false,
    })
}

/// `users` as one `mrkdwn` text that mentions each, where any is a user id.
fn mentioning(users: &[String]) -> Option<String> {
    let mentions: Vec<String> = users
        .iter()
        .filter(|user| user_id(user))
        .map(|user| format!("<@{user}>"))
        .collect();
    (!mentions.is_empty()).then(|| mentions.join(" "))
}

fn chunk_body(announcement: &Announcement, index: u32) -> Value {
    let mentioned = usize::try_from(index)
        .ok()
        .and_then(|index| announcement.mentioned_in(index));
    let text = mentioned.map_or_else(
        || {
            announcement
                .part(index)
                .map(|part| part.body().to_owned())
                .unwrap_or_default()
        },
        |users| mentioning(users).unwrap_or_default(),
    );
    let text = text.as_str();
    json!({
        "text": text,
        "blocks": [section(text)],
        "unfurl_links": false,
        "unfurl_media": false,
    })
}

fn with(mut body: Value, fields: &[(&str, Value)]) -> Value {
    body.as_object_mut().into_iter().for_each(|object| {
        object.extend(
            fields
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone())),
        );
    });
    body
}

/// The timestamp of the message `step` made, as `entry` recorded it.
pub(crate) fn posted<'a>(
    entry: &'a Entry,
    step: &Step,
    what: &'static str,
) -> Result<&'a str, Declined> {
    entry.message(step).ok_or(Declined::Missing(what))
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

pub(crate) fn step(
    slack: &Slack,
    step: &Step,
    announcement: &Announcement,
    entry: &Entry,
) -> Result<Request, Declined> {
    match (&slack.credential, step) {
        (_, Step::Crosspost) => Err(cannot("crosspost")),
        (_, Step::OpenThread) => Err(cannot("open a thread; its replies are the thread")),
        (_, Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes) => {
            Err(cannot("deliver to an inbox"))
        }
        (Credential::Webhook(url), Step::Post) => Ok(posted_json(
            slack,
            SecretText::secret(url.clone()),
            &announcement_body(slack, announcement, slack.route.subscribe.as_ref()),
        )),
        (Credential::Webhook(url), Step::Chunk(index)) => Ok(posted_json(
            slack,
            SecretText::secret(url.clone()),
            &chunk_body(announcement, *index),
        )),
        (Credential::Webhook(_), Step::Pin) => Err(webhook_cannot("pin")),
        (Credential::Webhook(_), Step::Unpin) => Err(webhook_cannot("unpin")),
        (Credential::Bot(_), Step::Post) => {
            let marks = &announcement.marks;
            let body = with(
                announcement_body(slack, announcement, slack.route.subscribe.as_ref()),
                &[
                    ("channel", json!(channel(slack)?)),
                    (
                        "metadata",
                        json!({
                            "event_type": EVENT,
                            "event_payload": {
                                ROUTE: marks.route.as_str(),
                                MARKER: marks.announcement.as_str(),
                            },
                        }),
                    ),
                ],
            );
            Ok(call(slack, CHAT_POST_MESSAGE, &body))
        }
        (Credential::Bot(_), Step::Chunk(index)) => {
            let channel = channel(slack)?;
            let root = posted(entry, &Step::Post, "the announcement's message")?;
            let body = with(
                chunk_body(announcement, *index),
                &[("channel", json!(channel)), ("thread_ts", json!(root))],
            );
            Ok(call(slack, CHAT_POST_MESSAGE, &body))
        }
        (Credential::Bot(_), Step::Pin) => {
            let channel = channel(slack)?;
            let post = posted(entry, &Step::Post, "the announcement's message")?;
            Ok(pin(slack, PINS_ADD, channel, post))
        }
        (Credential::Bot(_), Step::Unpin) => Ok(pins(slack, channel(slack)?)),
        (Credential::Webhook(_), Step::Edit { .. }) => Err(webhook_cannot("edit a message")),
        (Credential::Webhook(_), Step::Delete(_)) => Err(webhook_cannot("delete a message")),
        (_, Step::Rename(_)) => Err(cannot("rename a thread; its replies are the thread")),
        (Credential::Bot(_), Step::Edit { part, .. }) => {
            let ts = entry.part(*part).ok_or(NO_PART)?;
            let body = match part {
                0 => announcement_body(slack, announcement, slack.route.subscribe.as_ref()),
                chunk => chunk_body(announcement, *chunk),
            };
            let body = with(
                body,
                &[("channel", json!(channel(slack)?)), ("ts", json!(ts))],
            );
            Ok(call(slack, CHAT_UPDATE, &body))
        }
        (Credential::Bot(_), Step::Delete(part)) => {
            let ts = entry.part(*part).ok_or(NO_PART)?;
            let body = json!({ "channel": channel(slack)?, "ts": ts });
            Ok(call(slack, CHAT_DELETE, &body))
        }
    }
}

/// The call pinning or unpinning, as `method` says, the message `ts`.
pub(crate) fn pin(slack: &Slack, method: WebMethod, channel: &str, ts: &str) -> Request {
    call(
        slack,
        method,
        &json!({ "channel": channel, "timestamp": ts }),
    )
}

/// The read of the channel's pins.
pub(crate) fn pins(slack: &Slack, channel: &str) -> Request {
    get(
        slack,
        PINS_LIST,
        &format!("channel={}", unreserved(channel)),
    )
}
