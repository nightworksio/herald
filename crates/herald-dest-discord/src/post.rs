//! An announcement as the post Lunarlight's chat cuts into Discord's
//! messages, and what herald words in them itself.

use std::sync::Arc;

use herald_chat::{leading, linked, post};
use herald_core::{Announcement, Delivery, Measure, Phrase, RoleId, shortened};
use lunarlight_chat::{
    Button, Error, MOST_BUTTON_URL_CHARS, MOST_BUTTONS, MOST_DISCORD_THREAD_NAME_CHARS, Mention,
    Post, Style, Thread,
};
use lunarlight_http::Request;
use serde_json::{Map, Value, json};

use crate::discord::Discord;
use crate::interact::{SUBSCRIBE, subscribe_button};
use crate::interactions::snowflake;
use crate::request::Untaken;
use crate::target::posting;

/// `announcement`, delivered as `delivery` says, cut into the messages the
/// route's target sends: the one cut each step of it shares.
pub(crate) fn thread(
    discord: &Discord,
    announcement: &Announcement,
    delivery: &Delivery,
) -> Result<Arc<Thread>, Untaken> {
    let target = posting(discord)?;
    let post = written(discord, announcement, delivery)?;
    Ok(discord.cuts.cut(&target, post, &discord.profile())?)
}

/// `announcement` as a post: a button to each of its links Discord takes,
/// the subscribe button, a button for each offer, its colour, its time, whom
/// `delivery` and it mention, and its link carrying its marks.
fn written(
    discord: &Discord,
    announcement: &Announcement,
    delivery: &Delivery,
) -> Result<Post, Error> {
    let asking = asking(discord, announcement)?;
    let links: Vec<_> = announcement
        .buttons
        .iter()
        .filter(|link| link.url.len() <= MOST_BUTTON_URL_CHARS)
        .cloned()
        .collect();
    let [_, red, green, blue] = discord.look.colour(announcement.prerelease).0.to_be_bytes();
    let post = linked(
        post(announcement)?,
        &links,
        &discord.wording,
        MOST_BUTTONS.saturating_sub(asking.len()),
    )
    .color(red, green, blue)
    .time(announcement.occurred);
    let post = asking.into_iter().fold(post, Post::button);
    let post = mentions(announcement, delivery).fold(post, Post::mention);
    let Some(link) = &announcement.link else {
        return Ok(post);
    };
    leading(post, &announcement.marks.on(link))
}

/// Whom `delivery` and `announcement` mention: each role, then each user
/// whose id is written as Discord writes one.
fn mentions(announcement: &Announcement, delivery: &Delivery) -> impl Iterator<Item = Mention> {
    let roles = delivery.mentions.roles.iter().map(RoleId::as_str);
    let users = announcement.mentioned.iter().map(String::as_str);
    roles
        .map(Mention::role)
        .chain(users.filter(|user| snowflake(user)).map(Mention::user))
}

/// The subscribe button, where the route offers one and `announcement`'s
/// project fits its id, then a button for each offer the announcement
/// carries, labelled as its verb is worded and naming its offer (ADR-0098).
fn asking(discord: &Discord, announcement: &Announcement) -> Result<Vec<Button>, Error> {
    let wording = &discord.wording;
    let subscribe = subscribing(discord, announcement).map(|id| {
        let label = wording.text(Phrase::SubscribeButton);
        Button::action(label, &id, Style::Secondary)
            .or_else(|_| Button::action(label, SUBSCRIBE, Style::Secondary))
    });
    let offered = announcement
        .acts
        .iter()
        .flat_map(|acts| &acts.offered)
        .map(|offered| Button::action(&wording.label(offered), &offered.button(), Style::Primary));
    subscribe.into_iter().chain(offered).collect()
}

/// The id of the button that subscribes to `announcement`'s project, where
/// the route offers one.
fn subscribing(discord: &Discord, announcement: &Announcement) -> Option<String> {
    discord
        .route
        .subscribe
        .as_ref()
        .filter(|subscribe| subscribe.button && discord.credential.bot().is_some())
        .and_then(|_| subscribe_button(&announcement.project))
}

/// The member of a request's body that names the thread a post opens in a
/// forum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening {
    /// The bot's, which starts the thread.
    Started,
    /// The webhook's, whose message starts it.
    Hooked,
}

impl Opening {
    const fn member(self) -> &'static str {
        match self {
            Self::Started => "name",
            Self::Hooked => "thread_name",
        }
    }
}

/// `request`, which posts or edits `announcement`'s first message, in
/// herald's own words: its forum post's thread named as the route names it,
/// where it is `opening` one, and its subscribe button's id naming a project
/// `lunarlight_chat` writes in no button's id.
pub(crate) fn worded(
    discord: &Discord,
    announcement: &Announcement,
    mut request: Request,
    opening: Option<Opening>,
) -> Result<Request, Untaken> {
    let subscribing = subscribing(discord, announcement)
        .filter(|id| Button::action(SUBSCRIBE, id, Style::Secondary).is_err());
    if opening.is_none() && subscribing.is_none() {
        return Ok(request);
    }
    let mut body: Map<String, Value> = serde_json::from_slice(&request.body)
        .map_err(|error| Untaken::Unwritten(error.to_string()))?;
    if let Some(opening) = opening {
        body.insert(
            opening.member().to_owned(),
            json!(thread_name(announcement)),
        );
    }
    if let Some(id) = subscribing {
        rows(&mut body)
            .filter(|button| button.get("custom_id").is_some_and(|id| id == SUBSCRIBE))
            .for_each(|button| button["custom_id"] = json!(id));
    }
    request.body = Value::Object(body).to_string().into_bytes();
    Ok(request)
}

/// Each button of the message `body` posts, itself or as the first of a
/// forum's post.
fn rows(body: &mut Map<String, Value>) -> impl Iterator<Item = &mut Value> {
    let message = if body.contains_key("message") {
        body.get_mut("message").and_then(Value::as_object_mut)
    } else {
        Some(body)
    };
    message
        .and_then(|message| message.get_mut("components"))
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(|row| row.get_mut("components"))
        .filter_map(Value::as_array_mut)
        .flatten()
}

/// The name of the thread `announcement` opens: its own, or else its title,
/// or else its project, whichever first says anything.
pub(crate) fn thread_name(announcement: &Announcement) -> String {
    [
        announcement.thread.as_deref().unwrap_or_default(),
        announcement.title.plain(),
        &announcement.project,
    ]
    .into_iter()
    .map(threadable)
    .find(|name| !name.trim().is_empty())
    .unwrap_or_default()
}

/// `name` as Discord takes a thread's name: no longer than one may be, and
/// holding no control character.
pub(crate) fn threadable(name: &str) -> String {
    let shown: String = name.chars().filter(|char| !char.is_control()).collect();
    shortened(&shown, MOST_DISCORD_THREAD_NAME_CHARS, Measure::Chars)
}
