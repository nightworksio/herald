//! The permissions the bot holds in its route's channel, resolved as
//! Discord resolves them, against those the route's delivery needs
//! (ADR-0002, ADR-0004).

use herald_core::Delivery;
use herald_kinds::{Probe, Recorded};
use herald_ports::{Answered as _, Answering as _};
use lunarlight_http::Http;
use serde::Deserialize;

use crate::acts::{acts, needed};
use crate::audience::{Channel, Guild, MEMBER, Role, bits, laid};
use crate::discord::Discord;
use crate::request::{get, path};

/// A permission Discord grants in a server or a channel: its bit, and the
/// name Discord's client shows for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Permission {
    pub(crate) bit: u64,
    pub(crate) name: &'static str,
}

/// The permission to view a channel.
pub(crate) const VIEW_CHANNEL: Permission = Permission {
    bit: 1 << 10,
    name: "View Channel",
};
/// The permission to post in a channel and to open a forum's posts.
pub(crate) const SEND_MESSAGES: Permission = Permission {
    bit: 1 << 11,
    name: "Send Messages",
};
/// The permission to post in a thread.
pub(crate) const SEND_MESSAGES_IN_THREADS: Permission = Permission {
    bit: 1 << 38,
    name: "Send Messages in Threads",
};
/// The permission to open a thread from a message.
pub(crate) const CREATE_PUBLIC_THREADS: Permission = Permission {
    bit: 1 << 35,
    name: "Create Public Threads",
};
/// The permission to lock a thread, to change a locked one, and to pin a
/// forum's post.
pub(crate) const MANAGE_THREADS: Permission = Permission {
    bit: 1 << 34,
    name: "Manage Threads",
};
/// The permission to pin and unpin a message.
pub(crate) const PIN_MESSAGES: Permission = Permission {
    bit: 1 << 51,
    name: "Pin Messages",
};
/// The permission to read a channel's earlier messages and pins.
pub(crate) const READ_MESSAGE_HISTORY: Permission = Permission {
    bit: 1 << 16,
    name: "Read Message History",
};
/// The permission to give and take a server's roles.
pub(crate) const MANAGE_ROLES: Permission = Permission {
    bit: 1 << 28,
    name: "Manage Roles",
};
/// The permission that grants every other.
pub(crate) const ADMINISTRATOR: u64 = 1 << 3;
/// The permission to ping a role that is not mentionable.
const MENTION_EVERYONE: u64 = 1 << 17;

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

/// The bot as a member of the channel's server.
#[derive(Deserialize)]
struct Member {
    roles: Vec<String>,
}

/// The route's channel and the server it is in, by its id, as read.
#[derive(Clone, Copy)]
pub(crate) struct Placed<'a> {
    pub(crate) guild: &'a str,
    pub(crate) server: &'a Guild,
    pub(crate) channel: &'a Channel,
}

/// What the bot `bot` lacks in the channel `placed` names, of what a route
/// delivering as `delivery`, its announcements `recorded` so, needs, asked
/// through `http`.
pub(crate) async fn lacking<H: Http + ?Sized>(
    discord: &Discord,
    http: &H,
    (bot, placed): (&str, Placed<'_>),
    (delivery, recorded): (&Delivery, Recorded),
) -> Vec<Probe> {
    let unchecked = |why: String| {
        vec![Probe::Said(format!(
            "herald does not check the bot's permissions in the channel: {why}"
        ))]
    };
    let member = match member(discord, http, placed.guild, bot).await {
        Ok(member) => member,
        Err(why) => return unchecked(why),
    };
    let owner = placed.server.owner_id.as_deref() == Some(bot);
    let Some(base) = base(placed, &member, owner) else {
        return unchecked("Discord did not say what one of the bot's roles may do".to_owned());
    };
    let Some(granted) = channelled(base, placed, &member, bot) else {
        return unchecked("Discord did not say what the channel lets the bot do".to_owned());
    };
    let needed = needed(&acts(discord, delivery, recorded));
    let mut probes: Vec<Probe> = ORDER
        .iter()
        .filter(|permission| granted & permission.bit == 0)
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
        })
        .collect();
    probes.extend(mentioned(placed.server, delivery, granted));
    if let Some(subscribe) = &discord.route.subscribe {
        probes.extend(subscribing(
            placed.server,
            &member,
            base,
            owner,
            &subscribe.role,
        ));
    }
    probes
}

/// The bot's membership of `guild`, read through `http`, or why it is not.
async fn member<H: Http + ?Sized>(
    discord: &Discord,
    http: &H,
    guild: &str,
    bot: &str,
) -> Result<Member, String> {
    let path = path(&["guilds", guild, "members", bot]).map_err(|declined| declined.to_string())?;
    let answer = http.answer(get(discord, &path)).await.map_err(|error| {
        format!("Discord could not be asked which roles the bot holds: {error}")
    })?;
    if !answer.succeeded() {
        return Err(format!(
            "Discord would not say which roles the bot holds, as it answered {}",
            answer.status
        ));
    }
    serde_json::from_slice(answer.whole())
        .map_err(|_| "Discord's answer did not say which roles the bot holds".to_owned())
}

/// The roles of `server` that `member` holds.
fn held<'a>(server: &'a Guild, member: &'a Member) -> impl Iterator<Item = &'a Role> {
    server
        .roles
        .iter()
        .filter(|role| member.roles.contains(&role.id))
}

/// The bot's permissions across the server, before any channel's
/// overwrites: every permission for its owner, else `@everyone`'s with
/// each of its roles', every permission where one is Administrator.
fn base(placed: Placed<'_>, member: &Member, owner: bool) -> Option<u64> {
    if owner {
        return Some(u64::MAX);
    }
    let everyone = placed
        .server
        .roles
        .iter()
        .find(|role| role.id == placed.guild)
        .and_then(|role| bits(&role.permissions))?;
    let mut permissions = everyone;
    for role in held(placed.server, member) {
        permissions |= bits(&role.permissions)?;
    }
    Some(if permissions & ADMINISTRATOR == 0 {
        permissions
    } else {
        u64::MAX
    })
}

/// `base` with the channel's overwrites laid over it as Discord lays them:
/// `@everyone`'s, then those of the bot's roles together, then the bot's
/// own. Without View Channel nothing else is left, and without Send
/// Messages no role is pinged.
fn channelled(base: u64, placed: Placed<'_>, member: &Member, bot: &str) -> Option<u64> {
    if base & ADMINISTRATOR != 0 {
        return Some(u64::MAX);
    }
    let overwrites = &placed.channel.permission_overwrites;
    let of = |id: &str, kind: fn(u8) -> bool| {
        overwrites
            .iter()
            .find(|overwrite| kind(overwrite.kind) && overwrite.id == id)
    };
    let role = |kind: u8| kind != MEMBER;
    let own = |kind: u8| kind == MEMBER;
    let mut permissions = laid(base, of(placed.guild, role))?;
    let (mut allow, mut deny) = (0, 0);
    for id in &member.roles {
        if let Some(overwrite) = of(id, role) {
            allow |= bits(&overwrite.allow)?;
            deny |= bits(&overwrite.deny)?;
        }
    }
    permissions = (permissions & !deny) | allow;
    permissions = laid(permissions, of(bot, own))?;
    if permissions & VIEW_CHANNEL.bit == 0 {
        return Some(0);
    }
    if permissions & SEND_MESSAGES.bit == 0 {
        permissions &= !MENTION_EVERYONE;
    }
    Some(permissions)
}

/// What the route's mentions lack where the bot, granted `granted` in the
/// channel, pings a role of `server` that is not mentionable, or one the
/// server does not have.
fn mentioned(server: &Guild, delivery: &Delivery, granted: u64) -> Vec<Probe> {
    delivery
        .mentions
        .roles
        .iter()
        .filter_map(|mentioned| {
            let id = mentioned.as_str();
            let why = match server.roles.iter().find(|role| role.id == id) {
                None => format!("the server has no role {id}, so herald cannot ping it; mention a role of the channel's server"),
                Some(role) if role.mentionable || granted & MENTION_EVERYONE != 0 => return None,
                Some(role) => format!(
                    "the role {} ({id}) is not mentionable and the bot lacks Mention @everyone, @here, and All Roles in the channel, so herald cannot ping it; make the role mentionable, or give the bot's role that permission there",
                    role.name
                ),
            };
            Some(Probe::Route {
                key: Some("mentions"),
                why,
            })
        })
        .collect()
}

/// What the bot, holding `base` across the server and the roles `member`
/// lists, lacks to give and take the opt-in role `role`: Manage Roles, and
/// a role of its own above it. The server's owner lacks neither.
fn subscribing(server: &Guild, member: &Member, base: u64, owner: bool, role: &str) -> Vec<Probe> {
    let mut probes = Vec::new();
    let lacks = |why: String| Probe::Route {
        key: Some("subscribe"),
        why,
    };
    if base & MANAGE_ROLES.bit == 0 {
        let name = MANAGE_ROLES.name;
        probes.push(lacks(format!("the bot lacks {name} in the server, so herald cannot give or take the opt-in role as members subscribe and unsubscribe; give the bot's role {name}")));
    }
    let Some(opt_in) = server.roles.iter().find(|found| found.id == role) else {
        probes.push(lacks(format!("the server has no role {role}, so no member can subscribe to it; name a role of the channel's server")));
        return probes;
    };
    let highest = held(server, member).map(|held| held.position).max();
    if !owner && highest.is_none_or(|highest| highest <= opt_in.position) {
        probes.push(lacks(format!(
            "the opt-in role {} ({role}) is not below the bot's highest role, so herald cannot give or take it; move the bot's role above it in the server's roles",
            opt_in.name
        )));
    }
    probes
}
