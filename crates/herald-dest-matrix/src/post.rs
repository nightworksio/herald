//! An announcement as the post Lunarlight's chat cuts into Matrix's
//! messages, and the messages after it that herald writes itself, each
//! mentioning the subscribers the ones before had no room for.

use std::sync::Arc;

use herald_chat::{Untaken, post, web};
use herald_core::{Acts, Announcement, Duration};
use lunarlight_chat::{Error, Mention, Post, Target, Thread};
use serde_json::{Map, Value, json};

use crate::matrix::{MATRIX_TO, Matrix};
use crate::request::{HTML, user_id};

/// `announcement` cut into the messages `target`, the route's room, is sent:
/// the one cut each step of it shares.
pub(crate) fn thread(
    matrix: &Matrix,
    target: &Target,
    announcement: &Announcement,
) -> Result<Arc<Thread>, Untaken> {
    let post = written(matrix, announcement)?;
    Ok(matrix.cuts.cut(target, post, &matrix.profile())?)
}

/// `announcement` as a post: its marks, whom it mentions, the commands that
/// press the buttons it offers and its link carrying its marks, percent-encoded
/// so that what a message shows of it is where it leads.
fn written(matrix: &Matrix, announcement: &Announcement) -> Result<Post, Error> {
    let marks = &announcement.marks;
    let marked = post(announcement)?
        .marker(marks.announcement.as_str())?
        .route(marks.route.as_str())?;
    let post = mentionable(&announcement.mentioned)
        .map(Mention::user)
        .fold(marked, Post::mention);
    let post = match (&announcement.acts, &matrix.commanding) {
        (Some(acts), Some(commanding)) => post.footer(
            &commanding
                .wording
                .act_commands(&commands(acts, &commanding.prefix)),
        ),
        _ => post,
    };
    match &announcement.link {
        Some(link) => post.link(&web(&marks.on(link))),
        None => Ok(post),
    }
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

/// The users of `users` written as Matrix user ids, which can be mentioned.
fn mentionable(users: &[String]) -> impl Iterator<Item = &str> {
    users
        .iter()
        .map(String::as_str)
        .filter(|user| user_id(user))
}

/// The users the message `index` of `announcement` mentions, where it is one
/// after the messages `thread` holds.
pub(crate) fn after<'a>(
    announcement: &'a Announcement,
    thread: &Thread,
    index: usize,
) -> Option<&'a [String]> {
    let after = index.checked_sub(thread.len())?;
    announcement.mentioned_after.get(after).map(Vec::as_slice)
}

/// The content of a message that mentions `users` alone: as the plain body
/// writes them, and as pills.
pub(crate) fn mentioning(users: &[String]) -> Map<String, Value> {
    let users: Vec<&str> = mentionable(users).collect();
    let pills: Vec<String> = users
        .iter()
        .map(|user| format!("<a href=\"{MATRIX_TO}#/{user}\">{user}</a>"))
        .collect();
    [
        ("msgtype", json!("m.text")),
        ("body", json!(users.join(" "))),
        ("format", json!(HTML)),
        (
            "formatted_body",
            json!(format!("<p>{}</p>", pills.join(" "))),
        ),
        ("m.mentions", json!({ "user_ids": users })),
    ]
    .into_iter()
    .map(|(member, value)| (member.to_owned(), value))
    .collect()
}

#[cfg(test)]
mod tests;
