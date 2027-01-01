use herald_chat::Untaken;
use herald_core::itself::USER_AGENT;
use herald_core::media;
use herald_core::{Announcement, Declined, Entry, NO_PART, Step};
use herald_ports::Asking as _;
use lunarlight_chat::{Posted, Target, Vendor};
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use serde_json::{Map, Value, json};

use crate::mastodon::{Mastodon, PLATFORM};

/// Where the server takes a status.
const STATUSES: &str = "/api/v1/statuses";

/// Why Mastodon cannot take a step.
pub(crate) const fn cannot(what: &'static str) -> Declined {
    Declined::Cannot {
        platform: PLATFORM,
        what,
    }
}

/// A request of `method` to `path` on the server, sending `body` as the
/// account.
fn sending(mastodon: &Mastodon, method: Method, path: &str, body: Map<String, Value>) -> Request {
    let url = SecretText::plain(format!("{}{path}", mastodon.server));
    Request::new(method, url)
        .identified(USER_AGENT)
        .bearing(mastodon.token.clone())
        .header("Content-Type", SecretText::plain(media::JSON))
        .body(Value::Object(body).to_string())
}

/// What a status reads, `text`, in the route's language and behind its
/// content warning.
fn written(mastodon: &Mastodon, text: &str) -> Map<String, Value> {
    let route = &mastodon.route;
    let mut body = Map::new();
    body.insert("status".to_owned(), json!(text));
    body.extend(
        route
            .language
            .iter()
            .map(|language| ("language".to_owned(), json!(language))),
    );
    body.extend(
        route
            .content_warning
            .iter()
            .map(|warning| ("spoiler_text".to_owned(), json!(warning))),
    );
    body
}

fn status(mastodon: &Mastodon, text: &str, reply_to: Option<&str>, key: String) -> Request {
    let mut body = written(mastodon, text);
    body.insert(
        "visibility".to_owned(),
        json!(mastodon.route.visibility.as_str()),
    );
    body.extend(reply_to.map(|reply_to| ("in_reply_to_id".to_owned(), json!(reply_to))));
    sending(mastodon, Method::Post, STATUSES, body)
        .header("Idempotency-Key", SecretText::plain(key))
}

/// The status of `part` in the record `entry` keeps, and its id.
///
/// # Errors
///
/// Where none is recorded, or its id is not one a server speaking the
/// Mastodon API gives.
fn recorded(entry: &Entry, part: u32) -> Result<(&str, Posted), Declined> {
    let id = entry.part(part).ok_or(NO_PART)?;
    Posted::kept(Vendor::Mastodon, id)
        .map(|status| (id, status))
        .map_err(|_| Declined::Malformed("Mastodon status id"))
}

/// What `part` of `announcement` reads.
fn text_of(announcement: &Announcement, part: u32) -> String {
    match part {
        0 => first(announcement),
        chunk => announcement
            .part(chunk)
            .map(|part| part.body().to_owned())
            .unwrap_or_default(),
    }
}

fn first(announcement: &Announcement) -> String {
    let title = announcement.title.shown(crate::mastodon::MASTODON_MARKUP);
    let text = announcement.parts.first().map(herald_core::Text::body);
    let link = announcement
        .link
        .as_deref()
        .map(|link| announcement.marks.on(link));
    [Some(title.body()), text, link.as_deref()]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The request for `step` of `announcement`, given what `entry` says already
/// landed. herald writes each status itself, as it reads and under its own
/// key, and Lunarlight's `target` writes the rest.
///
/// # Errors
///
/// Where Mastodon cannot take the step, or an earlier step it needs is not
/// recorded.
pub(crate) fn step(
    (mastodon, target): (&Mastodon, &Target),
    step: &Step,
    announcement: &Announcement,
    entry: &Entry,
) -> Result<Request, Untaken> {
    match step {
        Step::Post => Ok(status(
            mastodon,
            &text_of(announcement, 0),
            None,
            entry.post_token(),
        )),
        Step::Chunk(index) => {
            let before = entry
                .before(*index)
                .ok_or(Declined::Missing(if *index > 1 {
                    "the status before it"
                } else {
                    "the announcement's status"
                }))?;
            Ok(status(
                mastodon,
                &text_of(announcement, *index),
                Some(before),
                entry.chunk_token(*index),
            ))
        }
        Step::Crosspost => Err(cannot("crosspost").into()),
        Step::OpenThread => Err(cannot("open a thread; its replies are the thread").into()),
        Step::Pin | Step::Unpin => Err(cannot("pin a route's announcement").into()),
        Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => {
            Err(cannot("deliver to an inbox").into())
        }
        Step::Edit { part, .. } => {
            let (id, _) = recorded(entry, *part)?;
            let body = written(mastodon, &text_of(announcement, *part));
            Ok(sending(
                mastodon,
                Method::Put,
                &format!("{STATUSES}/{id}"),
                body,
            ))
        }
        Step::Delete(part) => Ok(target.delete(&recorded(entry, *part)?.1)?),
        Step::Rename(_) => Err(cannot("rename a thread; its replies are the thread").into()),
    }
}
