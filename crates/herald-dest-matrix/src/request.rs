use herald_core::itself::USER_AGENT;
use herald_core::{ActLine, Declined, digest, media};
use herald_kinds::Telling;
use herald_ports::Asking as _;
use lunarlight_chat::{Posted, Vendor};
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use serde_json::{Map, Value, json};

use crate::matrix::Matrix;

/// The field of herald's answer to a press carrying the id of the button a
/// reply to it presses (ADR-0106).
pub(crate) const BUTTON: &str = "io.nightworks.herald.button";
/// The format of a message's sanitised HTML.
pub(crate) const HTML: &str = "org.matrix.custom.html";
/// Where the client-server API lies under the homeserver.
pub(crate) const CLIENT: &str = "/_matrix/client/v3";
/// The punctuation a user id's localpart may hold, the historical ones
/// included, that neither HTML nor a link's fragment reads.
const LOCALPART: &[u8] = b"!$()*+,-./;=?@_~";
/// The longest user id Matrix gives, in bytes.
const USER_ID: usize = 255;
/// The state event holding a room's pinned events.
pub(crate) const PINNED_EVENTS: &str = "m.room.pinned_events";
/// The event a message is.
pub(crate) const MESSAGE: &str = "m.room.message";
/// The relation of a message in a thread to the message it started under.
pub(crate) const THREAD: &str = "m.thread";

fn asking(method: Method, matrix: &Matrix, path: &str) -> Request {
    let url = format!("{}{CLIENT}{path}", matrix.homeserver);
    Request::new(method, SecretText::plain(url))
        .identified(USER_AGENT)
        .bearing(matrix.token.clone())
}

pub(crate) fn get(matrix: &Matrix, path: &str) -> Request {
    asking(Method::Get, matrix, path)
}

/// The path of the route's room.
///
/// # Errors
///
/// Where the room's id names nothing in a path.
pub(crate) fn room(matrix: &Matrix) -> Result<String, Declined> {
    Ok(format!("/rooms/{}", segment(&matrix.route.room)?))
}

/// The request posting `content`, which herald writes itself, to the
/// route's room under `transaction`.
///
/// # Errors
///
/// Where the room or the transaction names nothing in a path.
pub(crate) fn posting(
    matrix: &Matrix,
    transaction: &str,
    content: &Value,
) -> Result<Request, Declined> {
    let path = format!("{}/send/{MESSAGE}/{}", room(matrix)?, segment(transaction)?);
    Ok(asking(Method::Put, matrix, &path)
        .header("Content-Type", SecretText::plain(media::JSON))
        .body(content.to_string()))
}

/// `text` as one segment of a Matrix path, through the one segment
/// encoder (ADR-0067).
///
/// # Errors
///
/// Where it is empty, `.` or `..`: the step is declined.
pub(crate) fn segment(text: &str) -> Result<String, Declined> {
    Declined::segment(text, UNNAMED)
}

/// What a segment of a Matrix path is called where it names nothing.
const UNNAMED: &str = "Matrix id in the request's path";

/// The message whose event id is `id`, as the ledger records it.
///
/// # Errors
///
/// Where `id` is not shaped as a Matrix event id.
pub(crate) fn recorded(id: &str) -> Result<Posted, Declined> {
    Posted::kept(Vendor::Matrix, id).map_err(|_| Declined::Malformed("Matrix event id"))
}

/// Whether `user` is written as a Matrix user id, so it can be mentioned.
pub(crate) fn user_id(user: &str) -> bool {
    user.len() <= USER_ID
        && user
            .strip_prefix('@')
            .and_then(|rest| rest.split_once(':'))
            .is_some_and(|(local, server)| {
                !local.is_empty()
                    && local
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || LOCALPART.contains(&byte))
                    && !server.is_empty()
                    && server
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b".-:[]".contains(&byte))
            })
}

/// How a message relates to the thread it is in: started under `root`, and
/// a reply to `before` for clients that show no threads.
pub(crate) fn threaded(root: &Posted, before: &Posted) -> Value {
    json!({
        "rel_type": THREAD,
        "event_id": root.id(),
        "is_falling_back": true,
        "m.in_reply_to": { "event_id": before.id() },
    })
}

/// The request posting the line `telling` tells as a reply in its post's
/// thread, where its line says `thread`; its transaction id drawn from the
/// post, the time it is told at and the line (ADR-0108).
pub(crate) fn told(matrix: &Matrix, telling: &Telling<'_>) -> Option<Result<Request, Declined>> {
    match telling.line {
        ActLine::Thread => {}
        ActLine::Channel | ActLine::Reply | ActLine::None => return None,
    }
    let post = match recorded(telling.post) {
        Ok(post) => post,
        Err(declined) => return Some(Err(declined)),
    };
    let mut content = Map::new();
    content.insert("msgtype".to_owned(), json!("m.notice"));
    content.insert("body".to_owned(), json!(telling.text.body()));
    content.insert("m.mentions".to_owned(), json!({}));
    content.insert("m.relates_to".to_owned(), threaded(&post, &post));
    if let Some(html) = &telling.text.html() {
        content.insert("format".to_owned(), json!(HTML));
        content.insert("formatted_body".to_owned(), json!(html));
    }
    let drawn: String = digest(&format!(
        "{}/{}/{}",
        telling.post,
        telling.now,
        telling.text.body()
    ))
    .chars()
    .take(32)
    .collect();
    Some(posting(
        matrix,
        &format!("herald.told.{drawn}"),
        &Value::Object(content),
    ))
}
