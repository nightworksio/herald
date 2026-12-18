use herald_core::itself::USER_AGENT;
use herald_core::{
    ActLine, Acts, Announcement, Declined, Duration, Entry, Sent, Step, Waits, convert, digest,
    safe_url,
};
use herald_core::{media, status};
use herald_kinds::Telling;
use herald_ports::Asking as _;
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::SecretText;
use serde_json::{Map, Value, json};

use crate::matrix::{MATRIX, Matrix};
use crate::read::{failure, json};
use crate::revise;

/// The field of a message's content carrying its route's marker (ADR-0011).
pub(crate) const ROUTE: &str = "io.nightworks.herald.route";
/// The field of a message's content carrying its announcement's marker
/// (ADR-0011).
pub(crate) const MARKER: &str = "io.nightworks.herald.marker";
/// The field of herald's answer to a press carrying the id of the button a
/// reply to it presses (ADR-0106).
pub(crate) const BUTTON: &str = "io.nightworks.herald.button";
/// The format of a message's sanitised HTML.
pub(crate) const HTML: &str = "org.matrix.custom.html";
/// Where a mention and a permalink lead, as Matrix clients read them.
pub(crate) const MATRIX_TO: &str = "https://matrix.to/";
/// Where the client-server API lies under the homeserver.
pub(crate) const CLIENT: &str = "/_matrix/client/v3";
/// The punctuation a user id's localpart may hold, the historical ones
/// included, that neither HTML nor a link's fragment reads.
const LOCALPART: &[u8] = b"!$()*+,-./;=?@_~";
/// The state event holding a room's pinned events.
pub(crate) const PINNED_EVENTS: &str = "m.room.pinned_events";
/// The event a message is.
pub(crate) const MESSAGE: &str = "m.room.message";
/// The relation of a message in a thread to the message it started under.
pub(crate) const THREAD: &str = "m.thread";

/// Why Matrix cannot take a step.
pub(crate) const fn cannot(what: &'static str) -> Declined {
    Declined::Cannot {
        platform: MATRIX,
        what,
    }
}

fn authorised(request: Request, matrix: &Matrix) -> Request {
    request.identified(USER_AGENT).bearing(matrix.token.clone())
}

pub(crate) fn get(matrix: &Matrix, path: &str) -> Request {
    let url = format!("{}{CLIENT}{path}", matrix.homeserver);
    authorised(Request::new(Method::Get, SecretText::plain(url)), matrix)
}

pub(crate) fn put(matrix: &Matrix, path: &str, body: &Value) -> Request {
    let url = format!("{}{CLIENT}{path}", matrix.homeserver);
    authorised(Request::new(Method::Put, SecretText::plain(url)), matrix)
        .header("Content-Type", SecretText::plain(media::JSON))
        .body(body.to_string())
}

/// The path of the route's room, its id checked as one path segment:
/// made only by [`room`], so each request built from it has no check left
/// to fail (ADR-0067).
pub(crate) struct Room(String);

impl std::fmt::Display for Room {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The path of the route's room.
///
/// # Errors
///
/// Where the room's id names nothing in a path.
pub(crate) fn room(matrix: &Matrix) -> Result<Room, Declined> {
    Ok(Room(format!("/rooms/{}", segment(&matrix.route.room)?)))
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

/// The longest event id Matrix gives, in bytes.
const EVENT_ID: usize = 255;

/// Why a recorded event is not used: it is not shaped as an event id.
pub(crate) const MALFORMED_EVENT: Declined = Declined::Malformed("Matrix event id");

/// `id`, where it is shaped as a Matrix event id: `$` and printable ASCII,
/// at most 255 bytes. A room version 3 id's base64 may hold `/` or `+`,
/// which [`segment`] escapes.
pub(crate) fn event_id(id: &str) -> Result<&str, Declined> {
    let shaped = id.len() > 1
        && id.len() <= EVENT_ID
        && id.starts_with('$')
        && id.bytes().all(|byte| byte.is_ascii_graphic());
    shaped.then_some(id).ok_or(MALFORMED_EVENT)
}

/// Whether `user` is written as a Matrix user id, so it can be mentioned.
pub(crate) fn user_id(user: &str) -> bool {
    user.strip_prefix('@')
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

/// The commands that press the buttons `acts` offers, each as a member
/// types it after `prefix` (ADR-0106).
fn commands(acts: &Acts, prefix: &str) -> Vec<String> {
    acts.offered
        .iter()
        .map(|offered| match offered.snoozes {
            Some(length) => format!(
                "{prefix} {} {}",
                offered.verb.name(),
                Duration(length).written()
            ),
            None => format!("{prefix} {}", offered.verb.name()),
        })
        .collect()
}

pub(crate) fn announcement_content(matrix: &Matrix, announcement: &Announcement) -> Value {
    let first = announcement.parts.first();
    let title = announcement.title.shown(crate::matrix::MARKUP);
    let link = announcement
        .link
        .as_deref()
        .map(|link| announcement.marks.on(link));
    let mentioned = mentionable(&announcement.mentioned);
    let mut body = vec![title.body().to_owned()];
    let mut html = vec![format!(
        "<h4>{}</h4>",
        title.html().unwrap_or_default().trim_end()
    )];
    if let Some(text) = first.filter(|text| !text.body().is_empty()) {
        body.push(text.body().to_owned());
        html.push(text.html().map(str::to_owned).unwrap_or_default());
    }
    if let Some(link) = &link {
        body.push(link.clone());
        let href = safe_url(link);
        html.push(format!("<p><a href=\"{href}\">{href}</a></p>"));
    }
    if !mentioned.is_empty() {
        let (text, pills) = mentions(&mentioned);
        body.push(text);
        html.push(pills);
    }
    if let (Some(acts), Some(commanding)) = (&announcement.acts, &matrix.commanding) {
        let told = commanding
            .wording
            .act_commands(&commands(acts, &commanding.prefix));
        let (told, shown) = convert(&told, crate::matrix::MARKUP).into_parts();
        body.push(told);
        html.push(shown.unwrap_or_default());
    }
    let mut content = Map::new();
    content.insert("msgtype".to_owned(), json!("m.text"));
    content.insert("body".to_owned(), json!(body.join("\n\n")));
    content.insert("format".to_owned(), json!(HTML));
    content.insert("formatted_body".to_owned(), json!(html.join("\n")));
    content.insert("m.mentions".to_owned(), json!({ "user_ids": mentioned }));
    content.insert(ROUTE.to_owned(), json!(announcement.marks.route.as_str()));
    content.insert(
        MARKER.to_owned(),
        json!(announcement.marks.announcement.as_str()),
    );
    Value::Object(content)
}

/// The users of `users` written as Matrix user ids, which can be mentioned.
fn mentionable(users: &[String]) -> Vec<&str> {
    users
        .iter()
        .map(String::as_str)
        .filter(|user| user_id(user))
        .collect()
}

/// `users` mentioned: as the plain body writes them, and as pills.
fn mentions(users: &[&str]) -> (String, String) {
    let pills: Vec<String> = users
        .iter()
        .map(|user| format!("<a href=\"{MATRIX_TO}#/{user}\">{user}</a>"))
        .collect();
    (users.join(" "), format!("<p>{}</p>", pills.join(" ")))
}

pub(crate) fn chunk_content(
    announcement: &Announcement,
    index: u32,
    root: &str,
    before: &str,
) -> Value {
    let mentioned = usize::try_from(index)
        .ok()
        .and_then(|index| announcement.mentioned_in(index))
        .map(mentionable)
        .unwrap_or_default();
    let (body, html) = if mentioned.is_empty() {
        let part = announcement.part(index);
        (
            part.map(|part| part.body().to_owned()).unwrap_or_default(),
            part.and_then(|part| part.html().map(str::to_owned))
                .unwrap_or_default(),
        )
    } else {
        mentions(&mentioned)
    };
    let mentioning = if mentioned.is_empty() {
        json!({})
    } else {
        json!({ "user_ids": mentioned })
    };
    json!({
        "msgtype": "m.text",
        "body": body,
        "format": HTML,
        "formatted_body": html,
        "m.mentions": mentioning,
        "m.relates_to": {
            "rel_type": THREAD,
            "event_id": root,
            "is_falling_back": true,
            "m.in_reply_to": { "event_id": before },
        },
    })
}

pub(crate) fn posted<'a>(
    entry: &'a Entry,
    step: &Step,
    what: &'static str,
) -> Result<&'a str, Declined> {
    entry
        .message(step)
        .ok_or(Declined::Missing(what))
        .and_then(event_id)
}

pub(crate) fn sent(
    matrix: &Matrix,
    transaction: &str,
    content: &Value,
) -> Result<Request, Declined> {
    let path = format!("{}/send/{MESSAGE}/{}", room(matrix)?, segment(transaction)?);
    Ok(put(matrix, &path, content))
}

/// The request posting the line `telling` tells as a reply in its post's
/// thread, where its line says `thread`; its transaction id drawn from the
/// post, the time it is told at and the line (ADR-0108).
pub(crate) fn told(matrix: &Matrix, telling: &Telling<'_>) -> Option<Result<Request, Declined>> {
    match telling.line {
        ActLine::Thread => {}
        ActLine::Channel | ActLine::Reply | ActLine::None => return None,
    }
    let post = match event_id(telling.post) {
        Ok(post) => post,
        Err(declined) => return Some(Err(declined)),
    };
    let mut content = Map::new();
    content.insert("msgtype".to_owned(), json!("m.notice"));
    content.insert("body".to_owned(), json!(telling.text.body()));
    content.insert("m.mentions".to_owned(), json!({}));
    content.insert(
        "m.relates_to".to_owned(),
        json!({
            "rel_type": THREAD,
            "event_id": post,
            "is_falling_back": true,
            "m.in_reply_to": { "event_id": post },
        }),
    );
    if let Some(html) = &telling.text.html() {
        content.insert("format".to_owned(), json!(HTML));
        content.insert("formatted_body".to_owned(), json!(html));
    }
    let drawn: String = digest(&format!("{post}/{}/{}", telling.now, telling.text.body()))
        .chars()
        .take(32)
        .collect();
    Some(sent(
        matrix,
        &format!("herald.told.{drawn}"),
        &Value::Object(content),
    ))
}

pub(crate) fn step(
    matrix: &Matrix,
    step: &Step,
    announcement: &Announcement,
    entry: &Entry,
) -> Result<Request, Declined> {
    let key = announcement.key.to_string();
    match step {
        Step::Post => sent(
            matrix,
            &entry.post_token(),
            &announcement_content(matrix, announcement),
        ),
        Step::Chunk(index) => {
            let root = posted(entry, &Step::Post, "the announcement's message")?;
            let before = entry
                .before(*index)
                .ok_or(Declined::Missing("the message before it"))?;
            let content = chunk_content(announcement, *index, root, before);
            sent(matrix, &entry.chunk_token(*index), &content)
        }
        Step::Pin | Step::Unpin => Ok(pinned(matrix, &room(matrix)?)),
        Step::Crosspost => Err(cannot("crosspost")),
        Step::OpenThread => Err(cannot("open a thread; its replies are the thread")),
        Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => {
            Err(cannot("deliver to an inbox"))
        }
        Step::Edit { revision, part } => {
            revise::edit(matrix, (revision, *part), announcement, entry)
        }
        Step::Delete(part) => revise::redact(matrix, *part, &key, entry),
        Step::Rename(_) => Err(cannot("rename a thread; its replies are the thread")),
    }
}

/// The request reading the pinned events of the room at `room`.
pub(crate) fn pinned(matrix: &Matrix, room: &Room) -> Request {
    get(matrix, &format!("{room}/state/{PINNED_EVENTS}"))
}

/// The room's pinned events, as `response` holds them, or what the
/// homeserver's trouble means.
pub(crate) fn pins(response: &Response, waits: Waits) -> Result<Vec<String>, Sent> {
    if response.status == status::NOT_FOUND {
        return Ok(Vec::new());
    }
    if let Some(sent) = failure(response, waits) {
        return Err(sent);
    }
    Ok(json(response)
        .get("pinned")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect())
}

/// What a pin or unpin acts on, read before anything is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repin<'a> {
    /// The announcement's message is pinned.
    Pin(&'a str),
    /// The route's earlier pins are unpinned, the announcement's own kept:
    /// the one the store remembers, or else each of herald's own pins that
    /// carries the route's marker (ADR-0011).
    Unpin {
        post: &'a str,
        remembered: Option<&'a str>,
    },
}

pub(crate) fn pin_target<'a>(
    step: &Step,
    announcement: &'a Announcement,
    entry: &'a Entry,
) -> Result<Repin<'a>, Declined> {
    let post = posted(entry, &Step::Post, "the announcement's message")?;
    Ok(if *step == Step::Pin {
        Repin::Pin(post)
    } else {
        Repin::Unpin {
            post,
            remembered: announcement.replaces.as_deref(),
        }
    })
}

/// The room's pins with `post` added, where it is not pinned yet.
pub(crate) fn with(held: &[String], post: &str) -> Vec<String> {
    let mut pins = held.to_vec();
    if !pins.iter().any(|pinned| pinned == post) {
        pins.push(post.to_owned());
    }
    pins
}

/// The room's pins without `stale`, `post` kept whatever `stale` holds.
pub(crate) fn without(held: &[String], stale: &[String], post: &str) -> Vec<String> {
    held.iter()
        .filter(|pinned| *pinned == post || !stale.contains(pinned))
        .cloned()
        .collect()
}

/// The write setting the pins of the room at `room` to `pins`.
pub(crate) fn repinned(matrix: &Matrix, room: &Room, pins: &[String]) -> Request {
    put(
        matrix,
        &format!("{room}/state/{PINNED_EVENTS}"),
        &json!({ "pinned": pins }),
    )
}

/// The request reading the event `event` of the room at `room`.
///
/// # Errors
///
/// Where `event` names nothing in a path.
pub(crate) fn event(matrix: &Matrix, room: &Room, event: &str) -> Result<Request, Declined> {
    Ok(get(matrix, &format!("{room}/event/{}", segment(event)?)))
}

#[cfg(test)]
mod tests;
