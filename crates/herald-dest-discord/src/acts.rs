//! What the bot does in a route's channel, each act with the channel
//! permissions Discord's documentation asks of it: what doctor checks
//! before a post, and what a refusal for a missing permission names
//! (ADR-0002, ADR-0004).

use std::collections::BTreeMap;

use herald_core::{ActLine, Chore, Delivery, Edits, Entry, Pinning, Step};
use herald_kinds::Recorded;
use serde_json::Value;

use crate::discord::Discord;
use crate::permissions::{
    CREATE_PUBLIC_THREADS, MANAGE_THREADS, PIN_MESSAGES, Permission, READ_MESSAGE_HISTORY,
    SEND_MESSAGES, SEND_MESSAGES_IN_THREADS, VIEW_CHANNEL,
};
use crate::request::thread;

/// Discord's error code for a request the bot lacks a permission for.
const MISSING_PERMISSIONS: u64 = 50013;

/// One thing the bot does in a route's channel or in a thread opened there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// Sees the channel.
    See,
    /// Posts an announcement as a message in the channel.
    Post,
    /// Opens a forum's post for an announcement.
    OpenPost,
    /// Publishes its message to the channels following an announcement
    /// channel.
    Crosspost,
    /// Opens a thread from an announcement's message.
    OpenThread,
    /// Posts an overflow part into the announcement's thread.
    Overflow,
    /// Posts an overflow part into the channel, where there is no thread.
    OverflowInChannel,
    /// Pins or unpins a message.
    Pin,
    /// Pins or unpins a forum's post.
    PinPost,
    /// Locks a thread it opened.
    Lock,
    /// Archives a thread it opened.
    Archive,
    /// Edits or deletes its own message in the channel.
    Revise,
    /// Edits or deletes its own message in a thread it opened, or renames
    /// the thread.
    ReviseInThread,
    /// Reads the channel's pins for the route's earlier one.
    FindPin,
    /// Reads its posts back for their markers.
    ReadBack,
    /// Replies to an announcement with an action's line.
    Reply,
    /// Posts an action's line into the announcement's thread.
    TellInThread,
    /// Opens the announcement's thread for an action's line.
    OpenThreadToTell,
}

impl Act {
    /// The channel permissions Discord's documentation asks of the act.
    pub(crate) const fn needs(self) -> &'static [Permission] {
        match self {
            Self::See => &[VIEW_CHANNEL],
            Self::Post | Self::OpenPost | Self::Crosspost | Self::OverflowInChannel => {
                &[SEND_MESSAGES]
            }
            Self::OpenThread | Self::OpenThreadToTell => &[CREATE_PUBLIC_THREADS],
            Self::Overflow | Self::TellInThread => &[SEND_MESSAGES_IN_THREADS],
            Self::Pin => &[PIN_MESSAGES],
            Self::PinPost | Self::Lock | Self::ReviseInThread => &[MANAGE_THREADS],
            Self::Archive | Self::Revise => &[],
            Self::FindPin | Self::ReadBack => &[READ_MESSAGE_HISTORY],
            Self::Reply => &[SEND_MESSAGES, READ_MESSAGE_HISTORY],
        }
    }

    /// What herald cannot do without the act's permissions.
    pub(crate) const fn doing(self) -> &'static str {
        match self {
            Self::See => "see the channel",
            Self::Post => "post each announcement",
            Self::OpenPost => "open a post for each announcement",
            Self::Crosspost => "publish each announcement to the channels that follow the channel",
            Self::OpenThread => "open a thread from each announcement",
            Self::Overflow => "post the further parts of a long announcement in its thread",
            Self::OverflowInChannel => "post the further parts of a long announcement",
            Self::Pin => "pin each announcement and unpin the route's earlier one",
            Self::PinPost => "pin each announcement's post",
            Self::Lock => "lock the threads it opened",
            Self::Archive => "archive the threads it opened",
            Self::Revise => "edit or delete its own message",
            Self::ReviseInThread => {
                "change an announcement's thread or the parts posted in it once the thread is locked"
            }
            Self::FindPin => "find the route's earlier pin by its marker",
            Self::ReadBack => "read its posts back for the markers the store finds its records in",
            Self::Reply => "reply to an announcement with an action's line",
            Self::TellInThread => "tell an action's line in the announcement's thread",
            Self::OpenThreadToTell => "open the announcement's thread for an action's line",
        }
    }

    /// The bot's act taking `step` for a route of `discord`, given what
    /// `entry` says already landed; none for a webhook, which no channel
    /// permission binds, or for a step that is no act in a channel.
    pub(crate) fn of(discord: &Discord, step: &Step, entry: &Entry) -> Option<Self> {
        discord.credential.bot()?;
        let forum = discord.route.forum;
        let threaded = || thread(entry).ok().flatten().is_some();
        Some(match step {
            Step::Post if forum => Self::OpenPost,
            Step::Post => Self::Post,
            Step::Crosspost => Self::Crosspost,
            Step::OpenThread => Self::OpenThread,
            Step::Chunk(_) if threaded() => Self::Overflow,
            Step::Chunk(_) => Self::OverflowInChannel,
            Step::Pin | Step::Unpin if forum => Self::PinPost,
            Step::Pin | Step::Unpin => Self::Pin,
            Step::Edit { part, .. } | Step::Delete(part)
                if (*part == 0 && !forum) || !threaded() =>
            {
                Self::Revise
            }
            Step::Edit { .. } | Step::Delete(_) | Step::Rename(_) => Self::ReviseInThread,
            Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => return None,
        })
    }

    /// The bot's act doing `chore` to a thread it opened.
    pub(crate) const fn chore(chore: Chore) -> Self {
        match chore {
            Chore::Archive => Self::Archive,
            Chore::Lock => Self::Lock,
        }
    }

    /// What a refusal for a missing permission says of the act: the
    /// permissions it needs, or that Discord's documentation names none.
    pub(crate) fn missing(self) -> String {
        let doing = self.doing();
        match self.needs() {
            [] => format!(
                "Discord's documentation names no permission herald needs to {doing}, so herald names none"
            ),
            needs => format!(
                "herald cannot {doing} without {} in the channel; herald doctor --online names each permission the route lacks",
                listed(needs)
            ),
        }
    }
}

/// The names of `permissions`, as one phrase.
fn listed(permissions: &[Permission]) -> String {
    let names: Vec<&str> = permissions
        .iter()
        .map(|permission| permission.name)
        .collect();
    match names.as_slice() {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// Whether Discord's error `body` says the bot lacks a permission.
pub(crate) fn lacked(body: &Value) -> bool {
    body.get("code").and_then(Value::as_u64) == Some(MISSING_PERMISSIONS)
}

/// Each act a route of `discord` delivering as `delivery`, its
/// announcements `recorded` so, takes in its channel.
pub(crate) fn acts(discord: &Discord, delivery: &Delivery, recorded: Recorded) -> Vec<Act> {
    let forum = discord.route.forum;
    let thread = delivery.thread.as_ref();
    let mut acts = vec![Act::See, if forum { Act::OpenPost } else { Act::Post }];
    if delivery.crosspost {
        acts.push(Act::Crosspost);
    }
    if forum || thread.is_some() {
        acts.push(Act::Overflow);
    }
    if !forum && thread.is_some() {
        acts.push(Act::OpenThread);
    }
    if thread.is_some_and(|thread| thread.lock_after.is_some()) {
        acts.push(Act::Lock);
        if delivery.edits != Edits::None {
            acts.push(Act::ReviseInThread);
        }
    }
    match delivery.act.as_ref().map(|act| act.line) {
        Some(ActLine::Reply) => acts.push(Act::Reply),
        Some(ActLine::Thread) if !forum => {
            acts.extend([Act::TellInThread, Act::OpenThreadToTell]);
        }
        _ => {}
    }
    match (&delivery.pin, forum) {
        (None, _) => {}
        (Some(_), true) => acts.push(Act::PinPost),
        (Some(_), false) => acts.push(Act::Pin),
    }
    if delivery.pin == Some(Pinning::Markers) {
        acts.push(Act::FindPin);
    }
    if recorded == Recorded::Posts && !forum {
        acts.push(Act::ReadBack);
    }
    acts
}

/// Each channel permission `acts` need, with what herald does with it, in
/// the order the acts come.
pub(crate) fn needed(acts: &[Act]) -> BTreeMap<Permission, Vec<&'static str>> {
    let mut needed: BTreeMap<Permission, Vec<&'static str>> = BTreeMap::new();
    for act in acts {
        for permission in act.needs() {
            needed.entry(*permission).or_default().push(act.doing());
        }
    }
    needed
}

#[cfg(test)]
mod tests;
