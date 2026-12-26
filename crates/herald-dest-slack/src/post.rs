//! An announcement as the post Lunarlight's chat cuts into Slack's messages,
//! and the blocks of buttons herald writes under its first itself.

use std::sync::Arc;

use herald_chat::{Untaken, post, web};
use herald_core::{Announcement, Phrase};
use lunarlight_chat::{Error, Mention, Post, Target, Thread};
use lunarlight_http::Request;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::interact::{acts_block, subscribe_block};
use crate::request::user_id;
use crate::slack::Slack;

/// `announcement` cut into the messages `target` is sent: the one cut each
/// step of it shares.
pub(crate) fn thread(
    slack: &Slack,
    target: &Target,
    announcement: &Announcement,
) -> Result<Arc<Thread>, Untaken> {
    let post = written(announcement)?;
    Ok(slack.cuts.cut(target, post, &slack.profile())?)
}

/// `announcement` as a post: its marks, whom it mentions, each written as
/// Slack writes a member's id, and its link.
fn written(announcement: &Announcement) -> Result<Post, Error> {
    let marks = &announcement.marks;
    let marked = post(announcement)?
        .marker(marks.announcement.as_str())?
        .route(marks.route.as_str())?;
    let post = announcement
        .mentioned
        .iter()
        .chain(announcement.mentioned_after.iter().flatten())
        .filter(|user| user_id(user))
        .map(|user| Mention::user(user))
        .fold(marked, Post::mention);
    match &announcement.link {
        Some(link) => post.link(&web(link)),
        None => Ok(post),
    }
}

/// A message's body: its blocks, and every other member.
#[derive(Deserialize, Serialize)]
struct Body {
    blocks: Vec<Value>,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

/// `request`, which posts or edits `announcement`'s first message, with a
/// block of the button that subscribes to its project, where the route
/// offers one, and a block of the buttons that act on the forge, where it
/// carries any.
pub(crate) fn offering(
    slack: &Slack,
    announcement: &Announcement,
    mut request: Request,
) -> Result<Request, Untaken> {
    let subscribe = slack
        .route
        .subscribe
        .as_ref()
        .filter(|subscribe| subscribe.button)
        .map(|_| {
            let label = slack.wording.text(Phrase::SubscribeButton);
            subscribe_block(&announcement.project, label)
        });
    let acts = announcement
        .acts
        .as_ref()
        .map(|acts| acts_block(acts, &slack.wording));
    let offered: Vec<Value> = subscribe.into_iter().chain(acts).collect();
    if offered.is_empty() {
        return Ok(request);
    }
    let mut body: Body = serde_json::from_slice(&request.body)?;
    body.blocks.extend(offered);
    request.body = serde_json::to_vec(&body)?;
    Ok(request)
}
