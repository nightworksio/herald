//! Who may read a Slack route's channel, asked right before a run's first
//! advisories section is sent there: only a private channel shared with no
//! other organization is sent one (ADR-0067).

use herald_core::status;
use herald_kinds::Audience;
use herald_ports::Answering as _;
use lunarlight_chat::{Conversation, Error};
use lunarlight_http::Http;

use crate::options::OrgShared;
use crate::slack::Slack;
use crate::target::placed;

/// What herald asks before a run's first advisory send, as doctor names
/// it.
pub const ASKS: &str = "Slack's conversations.info whether the channel is private and shared with no other organization, through the bot token, which needs the groups:read scope (channels:read for a public channel)";

/// Why a route reached by an incoming webhook is not checked, and how to
/// make it checkable.
pub const UNCHECKED: &str = "a Slack incoming webhook cannot read who may read its channel; give the destination a bot token with the groups:read scope, so herald checks it";

/// Why a channel was not read where the bot token lacks the scope.
pub const SCOPELESS: &str = "the bot token lacks the scope conversations.info needs to say who may read the channel: groups:read for a private channel, channels:read for a public one; add it to the app and reinstall it";

/// The requests the check takes.
pub(crate) const REQUESTS: usize = 1;

/// What Slack answers a call its token's scopes do not cover.
const MISSING_SCOPE: &str = "missing_scope";

/// Who may read the channel of `slack`'s route, asked through `http`.
pub(crate) async fn audience<H: Http + ?Sized>(slack: &Slack, http: &H) -> Audience {
    let Some(token) = slack.credential.bot() else {
        return Audience::Unread(UNCHECKED.to_owned());
    };
    let asked = placed(slack, token).and_then(|target| {
        let request = target.conversation()?;
        Ok((target, request))
    });
    let (target, request) = match asked {
        Ok(asked) => asked,
        Err(untaken) => return Audience::Unread(untaken.to_string()),
    };
    match http.answer(request).await {
        Ok(answer) => match target.read_conversation(&answer) {
            Ok(channel) => read(channel, slack.org_shared),
            Err(error) => Audience::Unread(unsaid(&error)),
        },
        Err(error) => Audience::Unread(format!(
            "Slack could not be asked who may read the channel: {error}"
        )),
    }
}

/// Why `error`, Slack's answer, does not say who may read the channel.
fn unsaid(error: &Error) -> String {
    match (error.code(), error.status()) {
        (Some(MISSING_SCOPE), _) => SCOPELESS.to_owned(),
        (Some(code), _) => format!("Slack would not say who may read the channel ({code})"),
        (None, Some(answered)) if !status::succeeded(answered) => {
            format!("Slack would not say who may read the channel, as it answered {answered}")
        }
        _ => {
            "Slack did not say whether the channel is private and whom it is shared with".to_owned()
        }
    }
}

/// Who may read `channel`, one shared across its organization counting as
/// `org_shared` says.
fn read(channel: Conversation, org_shared: OrgShared) -> Audience {
    let public = if !channel.private() {
        Some("the channel is public: anyone in its workspace may join it")
    } else if channel.externally_shared() || channel.pending_externally_shared() {
        Some("the channel is shared with another organization through Slack Connect")
    } else if channel.org_shared() && org_shared == OrgShared::Public {
        Some(
            "the channel is shared with every workspace of its Enterprise Grid organization, which counts as public unless the destination says org_shared = \"private\"",
        )
    } else if channel.shared() && !channel.org_shared() {
        Some("the channel is shared beyond its workspace")
    } else {
        None
    };
    public.map_or(Audience::Private, |why| Audience::Public(why.to_owned()))
}

#[cfg(test)]
mod tests;
