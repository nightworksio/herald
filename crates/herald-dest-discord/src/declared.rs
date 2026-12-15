//! What a Discord destination may do at Discord (ADR-0100).

use herald_kinds::{Call, Host, Job, PINS, Permit, SECRET_URL, UNDOCUMENTED, When, call};
use lunarlight_http::Method;

use crate::permissions::{
    CREATE_PUBLIC_THREADS, MANAGE_ROLES, MANAGE_THREADS, PIN_MESSAGES, READ_MESSAGE_HISTORY,
    SEND_MESSAGES, SEND_MESSAGES_IN_THREADS, VIEW_CHANNEL,
};

const TOKEN: When = When::Set("token");
const ACT_IN_THREAD: When = When::All(&[
    When::Set("act"),
    When::Any(&[When::Is("act_line", "thread"), When::Unset("act_line")]),
]);
const SECRET: Call = call(Method::Post, SECRET_URL);
const MESSAGES: Call = call(Method::Post, "/api/v10/channels/{}/messages");
const MESSAGE_PATH: &str = "/api/v10/channels/{}/messages/{}";
const CHANNEL: &str = "/api/v10/channels/{}";
const PIN: &str = "/api/v10/channels/{}/messages/pins/{}";
const ROLE: &str = "/api/v10/guilds/{}/members/{}/roles/{}";
const ROLES: &str = "/api/v10/guilds/{}/roles";
const MESSAGE_DOCS: &str = "https://discord.com/developers/docs/resources/message";

/// What a Discord destination may do.
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "post, edit and delete each announcement by webhook",
        platform_permission: &[],
        why: "the webhook's URL holds its own token, bound to one channel, and edits and deletes only what it posted",
        documented: &[
            "https://discord.com/developers/docs/resources/webhook#edit-webhook-message",
            "https://discord.com/developers/docs/resources/webhook#delete-webhook-message",
        ],
        when: When::Set("webhook"),
        job: Job::Apart,
        calls: &[
            SECRET,
            call(Method::Get, SECRET_URL),
            call(Method::Patch, SECRET_URL),
            call(Method::Delete, SECRET_URL),
        ],
    },
    Permit {
        feature: "see the route's channel",
        platform_permission: &[VIEW_CHANNEL.name],
        why: "Discord denies a bot every permission in a channel it may not view",
        documented: &[
            "https://discord.com/developers/docs/topics/permissions#implicit-permissions",
        ],
        when: TOKEN,
        job: Job::Apart,
        calls: &[],
    },
    Permit {
        feature: "post each announcement, open a forum's post for it and publish it to an announcement channel's followers",
        platform_permission: &[SEND_MESSAGES.name],
        why: "Discord asks it to post in a channel, to open a forum's post, and to crosspost a message the bot posted",
        documented: &[
            "https://discord.com/developers/docs/resources/message#create-message",
            "https://discord.com/developers/docs/resources/channel#start-thread-in-forum-or-media-channel",
            "https://discord.com/developers/docs/resources/message#crosspost-message",
        ],
        when: TOKEN,
        job: Job::Apart,
        calls: &[
            MESSAGES,
            call(Method::Post, "/api/v10/channels/{}/threads"),
            call(Method::Post, "/api/v10/channels/{}/messages/{}/crosspost"),
        ],
    },
    Permit {
        feature: "post the further parts of a long announcement, and an action's line, in the announcement's thread",
        platform_permission: &[SEND_MESSAGES_IN_THREADS.name],
        why: "Discord asks it to post in a thread",
        documented: &[
            "https://discord.com/developers/docs/topics/permissions#permissions-bitwise-permission-flags",
        ],
        when: When::All(&[
            TOKEN,
            When::Any(&[When::Set("thread"), When::Set("forum"), ACT_IN_THREAD]),
        ]),
        job: Job::Apart,
        calls: &[MESSAGES],
    },
    Permit {
        feature: "open a thread from an announcement",
        platform_permission: &[CREATE_PUBLIC_THREADS.name],
        why: "Discord's permissions name it for opening a public thread; the endpoint's page names none",
        documented: &[
            "https://discord.com/developers/docs/topics/permissions#permissions-bitwise-permission-flags",
            "https://discord.com/developers/docs/resources/channel#start-thread-from-message",
        ],
        when: When::All(&[TOKEN, When::Any(&[When::Set("thread"), ACT_IN_THREAD])]),
        job: Job::Apart,
        calls: &[call(
            Method::Post,
            "/api/v10/channels/{}/messages/{}/threads",
        )],
    },
    Permit {
        feature: "lock the threads it opened, change one once it is locked, and pin a forum's post",
        platform_permission: &[MANAGE_THREADS.name],
        why: "Discord asks it to lock a thread, to change a locked thread or a message in it, and to set a thread's pinned flag; the thread's opener renames and archives it without it",
        documented: &[
            "https://discord.com/developers/docs/resources/channel#modify-channel",
            "https://discord.com/developers/docs/topics/threads#editing-&-deleting-threads",
            "https://discord.com/developers/docs/topics/threads#locked-threads",
        ],
        when: When::All(&[
            TOKEN,
            When::Any(&[
                When::Set("thread.lock_after"),
                When::All(&[When::Set("forum"), PINS]),
            ]),
        ]),
        job: Job::Apart,
        calls: &[call(Method::Patch, CHANNEL)],
    },
    Permit {
        feature: "rename and archive the threads it opened",
        platform_permission: &[],
        why: "Discord lets a thread's opener rename and archive it",
        documented: &[
            "https://discord.com/developers/docs/topics/threads#editing-&-deleting-threads",
        ],
        when: When::All(&[TOKEN, When::Set("thread")]),
        job: Job::Apart,
        calls: &[call(Method::Patch, CHANNEL)],
    },
    Permit {
        feature: "pin each announcement and unpin the route's earlier one",
        platform_permission: &[PIN_MESSAGES.name],
        why: "Discord asks it to pin or unpin a message",
        documented: &[
            "https://discord.com/developers/docs/resources/message#pin-message",
            "https://discord.com/developers/docs/resources/message#unpin-message",
        ],
        when: When::All(&[TOKEN, PINS]),
        job: Job::Apart,
        calls: &[call(Method::Put, PIN), call(Method::Delete, PIN)],
    },
    Permit {
        feature: "read its posts and pins back by their markers, and reply to an announcement with an action's line",
        platform_permission: &[READ_MESSAGE_HISTORY.name],
        why: "Discord returns a channel's messages and pins only with it, and asks it for a reply",
        documented: &[
            "https://discord.com/developers/docs/resources/message#get-channel-messages",
            "https://discord.com/developers/docs/resources/message#get-channel-pins",
            "https://discord.com/developers/docs/resources/message#get-channel-message",
            "https://discord.com/developers/docs/resources/message#message-reference-types",
        ],
        when: TOKEN,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v10/channels/{}/messages"),
            call(Method::Get, "/api/v10/channels/{}/messages/pins"),
            call(Method::Get, MESSAGE_PATH),
            MESSAGES,
        ],
    },
    Permit {
        feature: "edit and delete its own posts",
        platform_permission: &[],
        why: "Discord lets a message's author edit or delete it",
        documented: &[MESSAGE_DOCS],
        when: TOKEN,
        job: Job::Apart,
        calls: &[
            call(Method::Patch, MESSAGE_PATH),
            call(Method::Delete, MESSAGE_PATH),
        ],
    },
    Permit {
        feature: "read the bot's own user, the route's channel and server, the server's onboarding and active threads, and the bot's roles there",
        platform_permission: &[UNDOCUMENTED],
        why: "Discord's pages name no permission for these reads",
        documented: &[
            "https://discord.com/developers/docs/resources/user#get-current-user",
            "https://discord.com/developers/docs/resources/channel#get-channel",
            "https://discord.com/developers/docs/resources/guild#get-guild",
            "https://discord.com/developers/docs/resources/guild#get-guild-onboarding",
            "https://discord.com/developers/docs/resources/guild#list-active-guild-threads",
            "https://discord.com/developers/docs/resources/guild#get-guild-member",
            "https://discord.com/developers/docs/resources/guild#get-guild-roles",
        ],
        when: TOKEN,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v10/users/@me"),
            call(Method::Get, CHANNEL),
            call(Method::Get, "/api/v10/guilds/{}"),
            call(Method::Get, "/api/v10/guilds/{}/onboarding"),
            call(Method::Get, "/api/v10/guilds/{}/threads/active"),
            call(Method::Get, "/api/v10/guilds/{}/members/{}"),
            call(Method::Get, ROLES),
        ],
    },
    Permit {
        feature: "give and take a subscriber's opt-in role, and create one",
        platform_permission: &[MANAGE_ROLES.name],
        why: "Discord asks it to change a member's roles and the server's, below the bot's highest role",
        documented: &[
            "https://discord.com/developers/docs/resources/guild#add-guild-member-role",
            "https://discord.com/developers/docs/resources/guild#remove-guild-member-role",
            "https://discord.com/developers/docs/resources/guild#create-guild-role",
        ],
        when: When::All(&[TOKEN, When::Set("subscribe")]),
        job: Job::Apart,
        calls: &[
            call(Method::Put, ROLE),
            call(Method::Delete, ROLE),
            call(Method::Post, ROLES),
        ],
    },
    Permit {
        feature: "register its slash commands",
        platform_permission: &["applications.commands"],
        why: "Discord registers an app's commands where the app was authorized with this scope, which the bot scope includes",
        documented: &[
            "https://discord.com/developers/docs/interactions/application-commands#authorizing-your-application",
            "https://discord.com/developers/docs/interactions/application-commands#endpoints",
        ],
        when: When::All(&[TOKEN, When::Set("interactions")]),
        job: Job::Apart,
        calls: &[
            call(Method::Put, "/api/v10/applications/{}/commands"),
            call(Method::Put, "/api/v10/applications/{}/guilds/{}/commands"),
        ],
    },
    Permit {
        feature: "answer a command or a press",
        platform_permission: &[],
        why: "an interaction's token, in the answer's URL, is the answer's own credential for 15 minutes",
        documented: &[
            "https://discord.com/developers/docs/interactions/receiving-and-responding#responding-to-an-interaction",
            "https://discord.com/developers/docs/interactions/receiving-and-responding#followup-messages",
        ],
        when: When::Set("interactions"),
        job: Job::Apart,
        calls: &[SECRET, call(Method::Patch, SECRET_URL)],
    },
];

/// The hosts a Discord destination calls.
pub(crate) const HOSTS: &[Host] = &[
    Host {
        origin: "{api=https://discord.com/api/v10}",
        when: When::Any(&[TOKEN, When::Set("interactions")]),
    },
    Host {
        origin: "the webhook's URL",
        when: When::Set("webhook"),
    },
    Host {
        origin: "`wss://gateway.discord.gg`, and a resume URL under `discord.gg` or `interactions.domains`",
        when: When::Is("interactions.via", "gateway"),
    },
];

/// What a Discord destination's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "the bot token as `Authorization: Bot`, and herald's `User-Agent`; a webhook's or an interaction's own token in its URL",
    "each post's embed: its title, its first part, its colour, its time and a link holding its marker; its link and subscribe buttons, its role mentions and the user id of the person its event names that it mentions",
    "a subscriber's user id in the path, and `X-Audit-Log-Reason`, where it gives or takes the opt-in role",
    "the bot token, intents 0 and the operating system in the gateway's IDENTIFY, where interactions come by gateway",
];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use herald_kinds::declares;
    use herald_testing::{requested, unwritten};

    use super::*;

    #[test]
    fn every_request_its_fixtures_record_is_declared_and_every_declared_path_is_in_its_code() {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let found = requested(&crate_dir.join("fixtures")).unwrap();
        assert_ne!(found.len(), 0);
        for request in found {
            assert!(
                declares(PERMITS, &request.method, &request.path),
                "{} {} {}",
                request.file,
                request.method,
                request.path
            );
        }
        let paths = PERMITS
            .iter()
            .flat_map(|permit| permit.calls)
            .map(|call| call.path);
        assert_eq!(
            unwritten(paths, &[&crate_dir.join("src")]).unwrap(),
            Vec::<String>::new()
        );
    }
}
