//! Where Lunarlight's chat writes a Discord request to: the bot's channel,
//! forum or thread, or the route's webhook.

use herald_chat::{Untaken, limits};
use herald_core::Declined;
use lunarlight_chat::Target;
use lunarlight_http::Request;
use lunarlight_secret::{Secret, SecretText};

use crate::discord::Discord;
use crate::request::{UNNAMED, USER_AGENT, channel};

/// What the marks herald writes in a post's link are read back by: its
/// fragment is `#herald-<route>.<announcement>`.
const MARKING: &str = "herald";

/// The address a webhook's request is written to before the webhook's own
/// takes its place: a request shows the webhook's whole URL as its secret's
/// name, and a preview holds no URL.
const UNADDRESSED: &str = "https://webhook.invalid/webhook";

/// Why a request is not sent to the route's webhook.
const ELSEWHERE: &str = "the request is not one written to the webhook";

/// The channel or thread `place`, as the bot whose token is `token`.
pub(crate) fn placed(
    discord: &Discord,
    token: &Secret<String>,
    place: &str,
) -> Result<Target, Untaken> {
    Declined::segment(place, UNNAMED)?;
    Ok(held(
        discord,
        Target::discord(token.clone(), place)?.at(&discord.api)?,
    )
    .archive_after(discord.look.archive_after.into())?
    .marking(MARKING)?)
}

/// The route's webhook, posting into threads of its own where `threaded`.
pub(crate) fn hooked(discord: &Discord, threaded: bool) -> Result<Target, Untaken> {
    let target = Target::discord_webhook(Secret::new(UNADDRESSED.to_owned()))?;
    opening(held(discord, target), threaded)
}

/// Where the route posts its announcements: its channel, or its forum.
pub(crate) fn posting(discord: &Discord) -> Result<Target, Untaken> {
    let forum = discord.route.forum;
    match discord.credential.bot() {
        Some(token) => opening(placed(discord, token, channel(discord)?)?, forum),
        None => hooked(discord, forum),
    }
}

/// `target`, a forum where `forum`.
fn opening(target: Target, forum: bool) -> Result<Target, Untaken> {
    Ok(if forum { target.forum()? } else { target })
}

/// `target` held to the destination's own limits, naming herald.
fn held(discord: &Discord, target: Target) -> Target {
    target
        .identified(USER_AGENT)
        .limits(limits(&discord.profile()))
}

/// `request`, written by a [`hooked`] target, sent to the webhook `url`,
/// asked to show the message's buttons where `buttons`.
///
/// # Errors
///
/// Where no [`hooked`] target wrote it.
pub(crate) fn addressed(
    url: &Secret<String>,
    mut request: Request,
    buttons: bool,
) -> Result<Request, Untaken> {
    let written = request.url.expose();
    let rest = written
        .strip_prefix(UNADDRESSED)
        .ok_or_else(|| Untaken::Unwritten(ELSEWHERE.to_owned()))?;
    let asked = if buttons {
        let joint = if rest.contains('?') { '&' } else { '?' };
        format!("{rest}{joint}with_components=true")
    } else {
        rest.to_owned()
    };
    request.url = SecretText::secret(url.clone()).and(asked);
    Ok(request)
}

#[cfg(test)]
mod tests;
