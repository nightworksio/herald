use std::fmt;

use herald_chat::refusal;
use herald_core::media;
use herald_core::{Declined, Entry, Step};
use lunarlight_chat::{Error, Posted, Vendor};
use lunarlight_http::{Method, Request};
use lunarlight_secret::{Secret, SecretText};

use crate::discord::{DISCORD, Discord};
use crate::interactions::SNOWFLAKE_DIGITS;

/// Why Discord is not asked for a step: herald declines it, or the request
/// for it cannot be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Untaken {
    /// Herald declines the step.
    Declined(Declined),
    /// The request cannot be written, for the reason given.
    Unwritten(String),
}

impl From<Declined> for Untaken {
    fn from(declined: Declined) -> Self {
        Self::Declined(declined)
    }
}

impl From<Error> for Untaken {
    fn from(error: Error) -> Self {
        Self::Unwritten(refusal(&error))
    }
}

impl fmt::Display for Untaken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Declined(declined) => declined.fmt(f),
            Self::Unwritten(why) => f.write_str(why),
        }
    }
}

/// The path of `segments` under Discord's API, each through the one
/// segment encoder, so no id read from the config, the store or an answer
/// reaches another path (ADR-0067).
///
/// # Errors
///
/// Where a segment is empty, `.` or `..`: the step is declined.
pub(crate) fn path(segments: &[&str]) -> Result<String, Declined> {
    segments
        .iter()
        .try_fold(String::new(), |mut path, segment| {
            path.push('/');
            path.push_str(&Declined::segment(segment, UNNAMED)?);
            Ok(path)
        })
}

/// What a segment of a Discord path is called where it names nothing.
pub(crate) const UNNAMED: &str = "Discord id in the request's path";

/// Why a recorded message is not used: it is not digits alone.
const MALFORMED_MESSAGE: Declined = Declined::Malformed("Discord message id");
/// Why a recorded thread is not used: it is not digits alone.
const MALFORMED_THREAD: Declined = Declined::Malformed("Discord thread id");

/// Whether `id`, recorded from Discord's own answer, can name one segment
/// of a Discord path: digits alone, no longer than a snowflake.
fn numeric(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= *SNOWFLAKE_DIGITS.end()
        && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// The message `id` recorded, where it is digits alone.
pub(crate) fn recorded(id: &str) -> Result<Posted, Untaken> {
    if !numeric(id) {
        return Err(MALFORMED_MESSAGE.into());
    }
    Ok(Posted::kept(Vendor::Discord, id)?)
}

/// The thread `id` recorded, where it is digits alone, as the message that
/// opened it, whose id Discord gives it.
pub(crate) fn threaded(id: &str) -> Result<Posted, Untaken> {
    if !numeric(id) {
        return Err(MALFORMED_THREAD.into());
    }
    Ok(Posted::kept_in_thread(Vendor::Discord, id, id)?)
}

/// The URL of `segments` under the API root `api`.
pub(crate) fn endpoint(api: &str, segments: &[&str]) -> Result<SecretText, Declined> {
    Ok(SecretText::plain(format!("{api}{}", path(segments)?)))
}

/// A row of message components.
pub(crate) const ACTION_ROW: u8 = 1;
/// A button component.
pub(crate) const COMPONENT_BUTTON: u8 = 2;
/// The style of a button that acts on the forge: Discord's primary.
pub(crate) const BUTTON_STYLE_PRIMARY: u8 = 1;
pub(crate) const USER_AGENT: &str = concat!(
    "DiscordBot (",
    herald_core::repository!(),
    ", ",
    herald_core::version!(),
    ")"
);

/// Why a webhook cannot take a step.
pub(crate) const fn webhook_cannot(what: &'static str) -> Declined {
    Declined::WebhookCannot {
        platform: DISCORD,
        what,
    }
}

/// Why a bot with no channel cannot take a step.
const NO_CHANNEL: Declined = Declined::NoChannel { platform: DISCORD };

/// A request to Discord, sent as the bot where `bot` holds its token.
pub(crate) fn bare(method: Method, url: SecretText, bot: Option<&Secret<String>>) -> Request {
    let request = Request::new(method, url).header("User-Agent", SecretText::plain(USER_AGENT));
    match bot {
        Some(token) => request.header(
            "Authorization",
            SecretText::plain("Bot ").and_secret(token.clone()),
        ),
        None => request,
    }
}

/// A request to Discord carrying `body` as JSON, sent as the bot where
/// `bot` holds its token.
pub(crate) fn json(
    method: Method,
    url: SecretText,
    bot: Option<&Secret<String>>,
    body: String,
) -> Request {
    bare(method, url, bot)
        .header("Content-Type", SecretText::plain(media::JSON))
        .body(body)
}

/// The id of the message `entry` records the announcement posted as.
pub(crate) fn posted(entry: &Entry) -> Result<&str, Declined> {
    entry
        .message(&Step::Post)
        .ok_or(Declined::Missing("the announcement's message"))
}

/// The thread `entry` records, where it records one; refused where it is
/// not digits alone, rather than posting outside it.
pub(crate) fn thread(entry: &Entry) -> Result<Option<&str>, Declined> {
    [Step::OpenThread, Step::Post]
        .iter()
        .filter_map(|step| entry.facts(step))
        .find_map(|facts| facts.thread.as_deref())
        .filter(|thread| !thread.is_empty())
        .map(|thread| numeric(thread).then_some(thread).ok_or(MALFORMED_THREAD))
        .transpose()
}

/// The route's channel, which a bot needs.
pub(crate) fn channel(discord: &Discord) -> Result<&str, Declined> {
    discord
        .route
        .channel
        .as_deref()
        .filter(|channel| !channel.is_empty())
        .ok_or(NO_CHANNEL)
}

pub(crate) fn get(discord: &Discord, path: &str) -> Request {
    let url = format!("{}{path}", discord.api);
    bare(
        Method::Get,
        SecretText::plain(url),
        discord.credential.bot(),
    )
}
