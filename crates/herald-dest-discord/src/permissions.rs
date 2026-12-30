//! The permissions the bot holds in its route's channel, resolved as
//! Discord resolves them, against those the route's delivery needs
//! (ADR-0002, ADR-0004).

use herald_chat::refusal;
use herald_core::Delivery;
use herald_kinds::{Probe, Recorded};
use herald_ports::{Answered as _, Answering as _};
use jiff::Timestamp;
use lunarlight_chat::{self as chat, Account, Permissions, Target, Vendor};
use lunarlight_http::{Http, Response};
use serde::Deserialize;

use crate::acts::{acts, needed};
use crate::audience::{Guild, Role, Server, bits};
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
/// The permission that grants every other.
pub(crate) const ADMINISTRATOR: u64 = 1 << 3;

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

/// What the bot holds: itself as a member, the permissions its roles give it
/// in the channel, and until when a time-out holds it back from all but
/// viewing the channel and reading its history.
struct Held {
    member: Member,
    granted: Permissions,
    timed_out: Option<Timestamp>,
}

/// The route's channel, as Discord answered for it, and the server it is in.
#[derive(Clone, Copy)]
pub(crate) struct Placed<'a> {
    pub(crate) target: &'a Target,
    pub(crate) channel: &'a Response,
    pub(crate) server: &'a Server,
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
    (bot, placed): (&str, Placed<'_>),
    needs: Needs<'_>,
) -> Vec<Probe> {
    let Held {
        member,
        granted,
        timed_out,
    } = match held(http, (bot, placed), needs.now).await {
        Ok(held) => held,
        Err(why) => {
            return vec![Probe::Said(format!(
                "herald does not check the bot's permissions in the channel: {why}"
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
    let mentions = granted.holds(chat::Permission::MentionEveryone);
    probes.extend(mentioned(&placed.server.guild, needs.delivery, mentions));
    if let Some(subscribe) = &discord.route.subscribe {
        probes.extend(subscribing(placed.server, (bot, &member), &subscribe.role));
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

/// The bot `bot` as a member of the server `placed` names, the permissions
/// its roles give it in the channel, and until when it is timed out at
/// `now`, asked through `http`; or why they are not read.
async fn held<H: Http + ?Sized>(
    http: &H,
    (bot, placed): (&str, Placed<'_>),
    now: Timestamp,
) -> Result<Held, String> {
    let Server { id, answer, .. } = placed.server;
    let target = placed.target;
    let ([_, _, asked], account) = Account::kept(Vendor::Discord, bot)
        .and_then(|account| Ok((target.permissions(&account, id)?, account)))
        .map_err(|error| refusal(&error))?;
    let held = http.answer(asked).await.map_err(|error| {
        format!("Discord could not be asked which roles the bot holds: {error}")
    })?;
    if !held.succeeded() {
        return Err(format!(
            "Discord would not say which roles the bot holds, as it answered {}",
            held.status
        ));
    }
    let member = serde_json::from_slice(held.whole())
        .map_err(|_| "Discord's answer did not say which roles the bot holds".to_owned())?;
    let at = |time| target.read_permissions(&account, id, [placed.channel, answer, &held], time);
    let (granted, timed_out) = at(now)
        .and_then(|granted| match granted.timed_out() {
            Some(until) => at(until).map(|granted| (granted, Some(until))),
            None => Ok((granted, None)),
        })
        .map_err(|_| "Discord's answers did not say what the bot may do there".to_owned())?;
    Ok(Held {
        member,
        granted,
        timed_out,
    })
}

/// The roles of `server` that `member` holds.
fn roles<'a>(server: &'a Guild, member: &'a Member) -> impl Iterator<Item = &'a Role> {
    server
        .roles
        .iter()
        .filter(|role| member.roles.contains(&role.id))
}

/// Whether a member holding the roles `member` lists may give and take the
/// roles of `server`: whether `@everyone` or one of its own roles is granted
/// Manage Roles or Administrator.
fn manages(server: &Server, member: &Member) -> bool {
    let everyone = server
        .guild
        .roles
        .iter()
        .filter(|role| role.id == server.id);
    everyone
        .chain(roles(&server.guild, member))
        .filter_map(|role| bits(&role.permissions))
        .any(|granted| {
            [ADMINISTRATOR, MANAGE_ROLES.chat.bit()]
                .into_iter()
                .any(|managing| granted & managing != 0)
        })
}

/// What the route's mentions lack where the bot pings a role of `server` that
/// is not mentionable and does not hold Mention Everyone in the channel, as
/// `granted` says, or pings one the server does not have.
fn mentioned(server: &Guild, delivery: &Delivery, granted: bool) -> Vec<Probe> {
    delivery
        .mentions
        .roles
        .iter()
        .filter_map(|mentioned| {
            let id = mentioned.as_str();
            let why = match server.roles.iter().find(|role| role.id == id) {
                None => format!("the server has no role {id}, so herald cannot ping it; mention a role of the channel's server"),
                Some(role) if role.mentionable || granted => return None,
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

/// What the bot `bot`, holding the roles `member` lists, lacks to give and
/// take the opt-in role `role` of `server`: Manage Roles, and a role of its
/// own above it. The server's owner lacks neither.
fn subscribing(server: &Server, (bot, member): (&str, &Member), role: &str) -> Vec<Probe> {
    let mut probes = Vec::new();
    let lacks = |why: String| Probe::Route {
        key: Some("subscribe"),
        why,
    };
    let owner = server.guild.owner_id.as_deref() == Some(bot);
    if !owner && !manages(server, member) {
        let name = MANAGE_ROLES.name;
        probes.push(lacks(format!("the bot lacks {name} in the server, so herald cannot give or take the opt-in role as members subscribe and unsubscribe; give the bot's role {name}")));
    }
    let Some(opt_in) = server.guild.roles.iter().find(|found| found.id == role) else {
        probes.push(lacks(format!("the server has no role {role}, so no member can subscribe to it; name a role of the channel's server")));
        return probes;
    };
    let highest = roles(&server.guild, member).map(|held| held.position).max();
    if !owner && highest.is_none_or(|highest| highest <= opt_in.position) {
        probes.push(lacks(format!(
            "the opt-in role {} ({role}) is not below the bot's highest role, so herald cannot give or take it; move the bot's role above it in the server's roles",
            opt_in.name
        )));
    }
    probes
}
