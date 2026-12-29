//! Where Lunarlight's chat writes a Discord request to: the bot's channel,
//! forum or thread, or the route's webhook.

use herald_chat::{Untaken, limits};
use herald_ports::Credential;
use lunarlight_chat::Target;
use lunarlight_secret::Secret;

use crate::discord::Discord;
use crate::request::{USER_AGENT, channel};

/// What the marks herald writes in a post's link are read back by: its
/// fragment is `#herald-<route>.<announcement>`.
const MARKING: &str = "herald";

/// The channel or thread `place`, as the bot whose token is `token`.
pub(crate) fn placed(
    discord: &Discord,
    token: &Secret<String>,
    place: &str,
) -> Result<Target, Untaken> {
    let target = Target::discord(token.clone(), place)?.at(&discord.api)?;
    Ok(held(discord, target)?.archive_after(discord.look.archive_after.into())?)
}

/// The route's webhook at `url`, posting into threads of its own where
/// `threaded`. Its requests show its URL as its secret's name, and its posts
/// carry herald's marks as a bot's do.
pub(crate) fn hooked(
    discord: &Discord,
    url: &Secret<String>,
    threaded: bool,
) -> Result<Target, Untaken> {
    let target = Target::discord_webhook(url.clone())?
        .sealed()?
        .marking_links()?;
    opening(held(discord, target)?, threaded)
}

/// Where the route posts its announcements: its channel, or its forum.
pub(crate) fn posting(discord: &Discord) -> Result<Target, Untaken> {
    let forum = discord.route.forum;
    match &discord.credential {
        Credential::Bot(token) => opening(placed(discord, token, channel(discord)?)?, forum),
        Credential::Webhook(url) => hooked(discord, url, forum),
    }
}

/// `target`, a forum where `forum`.
fn opening(target: Target, forum: bool) -> Result<Target, Untaken> {
    Ok(if forum { target.forum()? } else { target })
}

/// `target` held to the destination's own limits, naming herald, a post's
/// marks in place of its link's own fragment.
fn held(discord: &Discord, target: Target) -> Result<Target, Untaken> {
    Ok(target
        .identified(USER_AGENT)
        .limits(limits(&discord.profile()))
        .marking(MARKING)?
        .replacing_fragments())
}

#[cfg(test)]
mod tests;
