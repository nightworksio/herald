//! The permissions the bot holds in its route's channel, resolved as
//! Discord resolves them, against those the route's delivery needs
//! (ADR-0002, ADR-0004).

use herald_chat::Untaken;
use herald_core::Delivery;
use herald_kinds::{Probe, Recorded};
use jiff::Timestamp;
use lunarlight_chat::{self as chat, Account, Permissions, Role, Standing, Vendor};
use lunarlight_http::Http;

use crate::acts::{acts, needed};
use crate::audience::{Placed, Question, unread};
use crate::discord::Discord;

/// A permission Discord grants in a server or a channel, and the name
/// Discord's client shows for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Permission {
    pub(crate) chat: chat::Permission,
    pub(crate) name: &'static str,
}

/// The permission to view a channel.
pub(crate) const VIEW_CHANNEL: Permission = Permission {
    chat: chat::Permission::ViewChannel,
    name: "View Channel",
};
/// The permission to post in a channel and to open a forum's posts.
pub(crate) const SEND_MESSAGES: Permission = Permission {
    chat: chat::Permission::SendMessages,
    name: "Send Messages",
};
/// The permission to post in a thread.
pub(crate) const SEND_MESSAGES_IN_THREADS: Permission = Permission {
    chat: chat::Permission::SendMessagesInThreads,
    name: "Send Messages in Threads",
};
/// The permission to open a thread from a message.
pub(crate) const CREATE_PUBLIC_THREADS: Permission = Permission {
    chat: chat::Permission::CreatePublicThreads,
    name: "Create Public Threads",
};
/// The permission to lock a thread, to change a locked one, and to pin a
/// forum's post.
pub(crate) const MANAGE_THREADS: Permission = Permission {
    chat: chat::Permission::ManageThreads,
    name: "Manage Threads",
};
/// The permission to pin and unpin a message.
pub(crate) const PIN_MESSAGES: Permission = Permission {
    chat: chat::Permission::PinMessages,
    name: "Pin Messages",
};
/// The permission to read a channel's earlier messages and pins.
pub(crate) const READ_MESSAGE_HISTORY: Permission = Permission {
    chat: chat::Permission::ReadMessageHistory,
    name: "Read Message History",
};
/// The permission to give and take a server's roles.
pub(crate) const MANAGE_ROLES: Permission = Permission {
    chat: chat::Permission::ManageRoles,
    name: "Manage Roles",
};

const HOLDING: Question = Question {
    what: "which roles the bot holds",
    refused: "",
};
const LISTING: Question = Question {
    what: "which roles the server has",
    refused: "",
};

/// The channel permissions a route may need, in the order doctor says
/// them.
const ORDER: [Permission; 7] = [
    VIEW_CHANNEL,
    SEND_MESSAGES,
    SEND_MESSAGES_IN_THREADS,
    CREATE_PUBLIC_THREADS,
    MANAGE_THREADS,
    PIN_MESSAGES,
    READ_MESSAGE_HISTORY,
];

/// What the bot holds: the permissions its roles give it in the channel,
/// where they place it in the server, and until when a time-out holds it back
/// from all but viewing the channel and reading its history.
struct Held {
    granted: Permissions,
    standing: Standing,
    timed_out: Option<Timestamp>,
}

/// What a route's permissions are checked for: how it delivers, how its
/// announcements are recorded, and when they are checked.
#[derive(Clone, Copy)]
pub(crate) struct Needs<'a> {
    pub(crate) delivery: &'a Delivery,
    pub(crate) recorded: Recorded,
    pub(crate) now: Timestamp,
}

/// What the bot `bot` lacks in the channel `placed` names, of what a route
/// of `needs` needs, asked through `http`.
pub(crate) async fn lacking<H: Http + ?Sized>(
    discord: &Discord,
    http: &H,
    (bot, placed): (&str, &Placed),
    needs: Needs<'_>,
) -> Vec<Probe> {
    let Held {
        granted,
        standing,
        timed_out,
    } = match held(http, (bot, placed), needs.now).await {
        Ok(held) => held,
        Err(untaken) => {
            return vec![Probe::Said(format!(
                "herald does not check the bot's permissions in the channel: {untaken}"
            ))];
        }
    };
    let needed = needed(&acts(discord, needs.delivery, needs.recorded));
    let mut probes: Vec<Probe> = timed_out.map(held_back).into_iter().collect();
    probes.extend(
        ORDER
            .iter()
            .filter(|permission| !granted.holds(permission.chat))
            .filter_map(|permission| {
                let name = permission.name;
                let uses = needed.get(permission)?;
                Some(Probe::Route {
                    key: Some("channel"),
                    why: format!(
                        "the bot lacks {name} in the channel, so herald cannot {}; give the bot's role {name} there",
                        uses.join(" or ")
                    ),
                })
            }),
    );
    let subscribe = discord.route.subscribe.as_ref();
    if needs.delivery.mentions.roles.is_empty() && subscribe.is_none() {
        return probes;
    }
    let roles = match listed(http, placed).await {
        Ok(roles) => roles,
        Err(untaken) => {
            probes.push(Probe::Said(format!(
                "herald does not check the roles the route names: {untaken}"
            )));
            return probes;
        }
    };
    let mentions = granted.holds(chat::Permission::MentionEveryone);
    probes.extend(mentioned(&roles, needs.delivery, mentions));
    if let Some(subscribe) = subscribe {
        probes.extend(subscribing(&roles, (placed, &standing), &subscribe.role));
    }
    probes
}

/// What a time-out that ends at `until` keeps the bot from.
fn held_back(until: Timestamp) -> Probe {
    Probe::Route {
        key: Some("channel"),
        why: format!(
            "the bot is timed out in the channel's server until {until}, so herald can only view the channel and read its history until then; end the bot's time-out in the server"
        ),
    }
}

/// The permissions the roles of the bot `bot` give it in the channel
/// `placed`, where they place it in the server, and until when it is timed out
/// at `now`, asked through `http`; or why they are not read.
async fn held<H: Http + ?Sized>(
    http: &H,
    (bot, placed): (&str, &Placed),
    now: Timestamp,
) -> Result<Held, Untaken> {
    let Placed {
        target,
        guild,
        channel,
        server,
    } = placed;
    let account = Account::kept(Vendor::Discord, bot)?;
    let [_, _, asked] = target.permissions(&account, guild)?;
    let member = HOLDING.asked(http, asked).await?;
    let at = |time| {
        let granted = target.read_permissions(&account, guild, [channel, server, &member], time)?;
        let standing = target.read_standing(&account, guild, [server, &member], time)?;
        Ok::<_, chat::Error>((granted, standing))
    };
    let ((granted, standing), timed_out) = at(now)
        .and_then(|held| match held.0.timed_out() {
            Some(until) => at(until).map(|held| (held, Some(until))),
            None => Ok((held, None)),
        })
        .map_err(|error| {
            unread(
                &error,
                "Discord's answers did not say what the bot may do there",
            )
        })?;
    Ok(Held {
        granted,
        standing,
        timed_out,
    })
}

/// The roles of the server `placed` is in, asked through `http`; or why they
/// are not read.
async fn listed<H: Http + ?Sized>(http: &H, placed: &Placed) -> Result<Vec<Role>, Untaken> {
    let request = placed.target.roles(&placed.guild)?;
    let answer = LISTING.asked(http, request).await?;
    Ok(placed.target.read_roles(&answer)?)
}

/// What the route's mentions lack where the bot pings one of `roles` that
/// is not mentionable and does not hold Mention Everyone in the channel, as
/// `granted` says, or pings one the server does not have.
fn mentioned(roles: &[Role], delivery: &Delivery, granted: bool) -> Vec<Probe> {
    delivery
        .mentions
        .roles
        .iter()
        .filter_map(|mentioned| {
            let id = mentioned.as_str();
            let why = match roles.iter().find(|role| role.id() == id) {
                None => format!("the server has no role {id}, so herald cannot ping it; mention a role of the channel's server"),
                Some(role) if role.mentionable() || granted => return None,
                Some(role) => format!(
                    "the role {} ({id}) is not mentionable and the bot lacks Mention @everyone, @here, and All Roles in the channel, so herald cannot ping it; make the role mentionable, or give the bot's role that permission there",
                    role.name()
                ),
            };
            Some(Probe::Route {
                key: Some("mentions"),
                why,
            })
        })
        .collect()
}

/// What the bot, placed in the server of `placed` as `standing` says, lacks to
/// give and take the opt-in role `role` of `roles`: Manage Roles, a role of
/// its own above it, and a role a member can be given. The server's owner
/// lacks neither of the first two.
fn subscribing(roles: &[Role], (placed, standing): (&Placed, &Standing), role: &str) -> Vec<Probe> {
    let mut probes = Vec::new();
    let lacks = |why: String| Probe::Route {
        key: Some("subscribe"),
        why,
    };
    if !standing.permissions().holds(MANAGE_ROLES.chat) {
        let name = MANAGE_ROLES.name;
        probes.push(lacks(format!("the bot lacks {name} in the server, so herald cannot give or take the opt-in role as members subscribe and unsubscribe; give the bot's role {name}")));
    }
    let Some(opt_in) = roles.iter().find(|found| found.id() == role) else {
        probes.push(lacks(format!("the server has no role {role}, so no member can subscribe to it; name a role of the channel's server")));
        return probes;
    };
    let name = opt_in.name();
    if role == placed.guild || opt_in.managed() {
        probes.push(lacks(format!(
            "the opt-in role {name} ({role}) is every member's or an integration's own, so no member can be given it; name a role made for subscribers"
        )));
    } else if !standing.owner() && standing.highest() <= opt_in.position() {
        probes.push(lacks(format!(
            "the opt-in role {name} ({role}) is not below the bot's highest role, so herald cannot give or take it; move the bot's role above it in the server's roles"
        )));
    }
    probes
}
