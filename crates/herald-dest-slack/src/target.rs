//! Where Lunarlight's chat writes a Slack request to: the route's channel, as
//! the bot whose token the destination holds, or the route's webhook.

use herald_chat::{UNADDRESSED, Untaken, limits};
use herald_core::itself::USER_AGENT;
use herald_ports::Credential;
use lunarlight_chat::Target;
use lunarlight_secret::Secret;

use crate::request::channel;
use crate::slack::Slack;

/// The type of the metadata event whose payload carries a post's marks, its
/// `marker` and its `route` (ADR-0011).
const MARKING: &str = "herald_announcement";

/// The route's channel, as the bot whose token is `token`, in the workspace
/// the destination names where it names one.
///
/// # Errors
///
/// Where the route names no channel, or the API, the token, the channel or
/// the workspace is none a request may name.
pub(crate) fn placed(slack: &Slack, token: &Secret<String>) -> Result<Target, Untaken> {
    let target = Target::slack(token.clone(), channel(slack)?)?.at(&slack.api)?;
    let target = match &slack.team {
        Some(team) => target.in_team(team)?,
        None => target,
    };
    Ok(held(slack, target).marking(MARKING)?)
}

/// Where the route posts its announcements: its channel, or its webhook,
/// whose own address takes the place of the one its requests are written to.
///
/// # Errors
///
/// As [`placed`].
pub(crate) fn posting(slack: &Slack) -> Result<Target, Untaken> {
    match &slack.credential {
        Credential::Bot(token) => placed(slack, token),
        Credential::Webhook(_) => {
            let target = Target::slack_webhook(Secret::new(UNADDRESSED.to_owned()))?;
            Ok(held(slack, target))
        }
    }
}

/// `target` held to the destination's own limits, naming herald.
fn held(slack: &Slack, target: Target) -> Target {
    target
        .identified(USER_AGENT)
        .limits(limits(&slack.profile()))
}
