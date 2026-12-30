//! Who may view a Discord route's channel, asked right before a run's first
//! advisories section is sent there: a channel is private only where its
//! server's `@everyone` may not view it, every role that may is one the
//! route's `viewers` lists, no member is let in by an overwrite of their
//! own the route does not list, and the server's onboarding hands neither
//! the channel nor such a role to whoever joins (ADR-0067).

use std::collections::BTreeSet;

use herald_chat::Untaken;
use herald_kinds::Audience;
use herald_ports::Answering as _;
use lunarlight_chat::{Error, Kind, Target, Viewers};
use lunarlight_http::{Http, Request, Response};

use crate::discord::Discord;
use crate::interactions::snowflake;
use crate::target;

/// What herald asks before a run's first advisory send, as doctor names
/// it.
pub const ASKS: &str = "Discord for the channel's permission overwrites, its server's roles and its server's onboarding, through the bot token, which must see the channel";

/// Why a route reached by a webhook is not checked, and how to make it
/// checkable.
pub const UNCHECKED: &str = "a Discord webhook cannot read who may view its channel; give the destination a bot token that sees the channel, so herald checks it";

/// The requests the check takes: the channel, its server, then the
/// server's onboarding.
pub(crate) const REQUESTS: usize = 3;

/// Why a thread is not read, and what to route to in its place.
const THREAD: &str = "the route's channel is a thread, whose audience herald does not read; route to its parent channel";

/// What Discord is asked, as a refusal words it.
#[derive(Clone, Copy)]
pub(crate) struct Question {
    /// What it is asked to say.
    pub(crate) what: &'static str,
    /// What more is said where it refuses.
    pub(crate) refused: &'static str,
}

const VIEWING: Question = Question {
    what: "who may view the channel",
    refused: "; Discord's documentation names no permission for reading a channel, its server or the server's onboarding, so herald names none to give the bot",
};

impl Question {
    /// What Discord answers `request`, which asks this, through `http`; or
    /// why it does not say.
    pub(crate) async fn asked<H: Http + ?Sized>(
        self,
        http: &H,
        request: Request,
    ) -> Result<Response, Untaken> {
        let Self { what, refused } = self;
        let answer = http.answer(request).await.map_err(|error| {
            Untaken::Unwritten(format!("Discord could not be asked {what}: {error}"))
        })?;
        if answer.succeeded() {
            Ok(answer)
        } else {
            Err(Untaken::Unwritten(format!(
                "Discord would not say {what}, as it answered {}{refused}",
                answer.status
            )))
        }
    }
}

/// Why Discord's answers were not read, as `error` says: the channel is a
/// thread, or else `otherwise`.
pub(crate) fn unread(error: &Error, otherwise: &str) -> Untaken {
    let why = if error.reason() == Kind::Unsupported {
        THREAD
    } else {
        otherwise
    };
    Untaken::Unwritten(why.to_owned())
}

/// The route's channel and the server it is in, as Discord answered for each.
pub(crate) struct Placed {
    pub(crate) target: Target,
    pub(crate) guild: String,
    pub(crate) channel: Response,
    pub(crate) server: Response,
}

impl Placed {
    /// The channel of `target`, which Discord answered `channel` for, and the
    /// server it is in, asked through `http`; or why they are not read.
    pub(crate) async fn within<H: Http + ?Sized>(
        http: &H,
        target: Target,
        channel: Response,
    ) -> Result<Self, Untaken> {
        let guild = target
            .read_guild(&channel)
            .map_err(|error| unread(&error, UNREAD))?
            .ok_or_else(|| {
                Untaken::Unwritten("Discord did not say which server the channel is in".to_owned())
            })?;
        let [_, server, _] = target.viewers(&guild)?;
        let server = VIEWING.asked(http, server).await?;
        Ok(Self {
            target,
            guild,
            channel,
            server,
        })
    }

    /// Who may view the channel, once the server's onboarding is asked for
    /// through `http`; or why that is not read.
    async fn viewers<H: Http + ?Sized>(&self, http: &H) -> Result<Viewers, Untaken> {
        let [_, _, onboarding] = self.target.viewers(&self.guild)?;
        let onboarding = VIEWING.asked(http, onboarding).await?;
        self.target
            .read_viewers(&self.guild, [&self.channel, &self.server, &onboarding])
            .map_err(|error| unread(&error, UNREAD))
    }

    /// Whether the channel is private to those the route of `discord` lists,
    /// asked through `http`.
    pub(crate) async fn audience<H: Http + ?Sized>(&self, discord: &Discord, http: &H) -> Audience {
        match self.viewers(http).await {
            Ok(viewers) => judged(&viewers, &discord.route.viewers),
            Err(untaken) => Audience::Unread(untaken.to_string()),
        }
    }
}

/// What is said where Discord's answers do not say all of who may view a
/// channel.
const UNREAD: &str = "Discord's answer did not say who may view the channel";

/// Who may view the channel of `discord`'s route, asked through `http`.
pub(crate) async fn audience<H: Http + ?Sized>(discord: &Discord, http: &H) -> Audience {
    let Some(token) = discord.credential.bot() else {
        return Audience::Unread(UNCHECKED.to_owned());
    };
    let Some(channel) = discord
        .route
        .channel
        .as_deref()
        .filter(|channel| snowflake(channel))
    else {
        return Audience::Unread("the route names no channel id".to_owned());
    };
    let placed = async {
        let target = target::placed(discord, token, channel)?;
        let channel = VIEWING.asked(http, target.guild()?).await?;
        Placed::within(http, target, channel).await
    };
    match placed.await {
        Ok(placed) => placed.audience(discord, http).await,
        Err(untaken) => Audience::Unread(untaken.to_string()),
    }
}

/// Whether a channel `viewers` may view is private to the roles and members
/// `listed`.
fn judged(viewers: &Viewers, listed: &[String]) -> Audience {
    if viewers.everyone() {
        return Audience::Public(
            "everyone in its server may view the channel, as its @everyone role and the channel's permission overwrites allow View Channel".to_owned(),
        );
    }
    let listed: BTreeSet<&str> = listed.iter().map(String::as_str).collect();
    let roles = viewers
        .roles()
        .iter()
        .filter(|role| !listed.contains(role.id()))
        .map(|role| format!("the role {} ({})", role.name(), role.id()));
    let members = viewers
        .members()
        .iter()
        .filter(|member| !listed.contains(member.as_str()))
        .map(|member| format!("the member {member}"));
    let extra: Vec<String> = roles.chain(members).collect();
    if !extra.is_empty() {
        return Audience::Public(format!(
            "{} may view the channel and the route's viewers does not list them",
            extra.join(", ")
        ));
    }
    if viewers.shown_on_joining() {
        return Audience::Public(
            "the server's onboarding shows the channel to whoever joins".to_owned(),
        );
    }
    match viewers.roles_on_joining().next() {
        Some(role) => Audience::Public(format!(
            "the server's onboarding lets whoever joins take the role {} ({}), which may view the channel",
            role.name(),
            role.id()
        )),
        None => Audience::Private,
    }
}
