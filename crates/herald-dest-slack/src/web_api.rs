//! The Slack Web API methods herald calls with its bot token, each with the
//! bot scopes Slack's method page lists for it in public and private
//! channels. The app manifest asks for every scope they name.

use herald_kinds::{Call, Host, Job, PINS, Permit, SECRET_URL, When};
use lunarlight_http::Method;

/// A Web API method and the bot scopes it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WebMethod {
    /// The request that calls it, its path under the default API base.
    pub(crate) call: Call,
    /// The bot scopes it needs.
    pub(crate) scopes: &'static [&'static str],
}

/// The path under which the default API base serves each method.
const PATH: &str = "/api/";

/// The Web API method `$name`, called with `$method`, needing `$scopes`.
macro_rules! web_method {
    ($method:ident, $name:literal, $scopes:expr) => {
        WebMethod {
            call: Call {
                method: Method::$method,
                path: concat!("/api/", $name),
            },
            scopes: $scopes,
        }
    };
}

impl WebMethod {
    /// The method's name, as its URL ends.
    pub(crate) fn name(self) -> &'static str {
        self.call.path.strip_prefix(PATH).unwrap_or(self.call.path)
    }
}

const HISTORY: &[&str] = &["channels:history", "groups:history"];

/// Who the token is.
pub(crate) const AUTH_TEST: WebMethod = web_method!(Get, "auth.test", &[]);
/// The bot user behind a bot id.
pub(crate) const BOTS_INFO: WebMethod = web_method!(Get, "bots.info", &["users:read"]);
/// A message's permalink.
pub(crate) const CHAT_GET_PERMALINK: WebMethod = web_method!(Get, "chat.getPermalink", &[]);
/// A message deleted.
pub(crate) const CHAT_DELETE: WebMethod = web_method!(Post, "chat.delete", &["chat:write"]);
/// A message posted.
pub(crate) const CHAT_POST_MESSAGE: WebMethod =
    web_method!(Post, "chat.postMessage", &["chat:write"]);
/// A message edited.
pub(crate) const CHAT_UPDATE: WebMethod = web_method!(Post, "chat.update", &["chat:write"]);
/// A channel's messages.
pub(crate) const CONVERSATIONS_HISTORY: WebMethod =
    web_method!(Get, "conversations.history", HISTORY);
/// Who may read a channel: whether it is private, and whom it is shared
/// with.
pub(crate) const CONVERSATIONS_INFO: WebMethod =
    web_method!(Get, "conversations.info", &["channels:read", "groups:read"]);
/// A thread's replies.
pub(crate) const CONVERSATIONS_REPLIES: WebMethod =
    web_method!(Get, "conversations.replies", HISTORY);
/// A message pinned.
pub(crate) const PINS_ADD: WebMethod = web_method!(Post, "pins.add", &["pins:write"]);
/// A channel's pins.
pub(crate) const PINS_LIST: WebMethod = web_method!(Get, "pins.list", &["pins:read"]);
/// A message unpinned.
pub(crate) const PINS_REMOVE: WebMethod = web_method!(Post, "pins.remove", &["pins:write"]);

/// Every method herald calls with its bot token.
pub(crate) const METHODS: [WebMethod; 12] = [
    AUTH_TEST,
    BOTS_INFO,
    CHAT_DELETE,
    CHAT_GET_PERMALINK,
    CHAT_POST_MESSAGE,
    CHAT_UPDATE,
    CONVERSATIONS_HISTORY,
    CONVERSATIONS_INFO,
    CONVERSATIONS_REPLIES,
    PINS_ADD,
    PINS_LIST,
    PINS_REMOVE,
];

/// The app-level token's call that opens a Socket Mode connection.
pub(crate) const APPS_CONNECTIONS_OPEN: WebMethod =
    web_method!(Post, "apps.connections.open", &["connections:write"]);

/// A post by incoming webhook, or an answer to a response URL.
const SECRET: Call = Call {
    method: Method::Post,
    path: SECRET_URL,
};

const TOKEN: When = When::Set("token");

/// What a Slack destination may do (ADR-0100), built from the methods
/// above.
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "post each announcement by incoming webhook",
        platform_permission: &[],
        why: "the webhook's URL is its own credential, bound to one channel",
        documented: &[],
        when: When::Set("webhook"),
        job: Job::Apart,
        calls: &[SECRET],
    },
    Permit {
        feature: "post, edit and delete its own posts",
        platform_permission: CHAT_POST_MESSAGE.scopes,
        why: "Slack asks it to post as the bot, and to edit or delete what the bot posted",
        documented: &[],
        when: TOKEN,
        job: Job::Apart,
        calls: &[CHAT_POST_MESSAGE.call, CHAT_UPDATE.call, CHAT_DELETE.call],
    },
    Permit {
        feature: "link to each post and name the bot",
        platform_permission: AUTH_TEST.scopes,
        why: "a permalink and the token's own identity need no scope",
        documented: &[],
        when: TOKEN,
        job: Job::Apart,
        calls: &[CHAT_GET_PERMALINK.call, AUTH_TEST.call],
    },
    Permit {
        feature: "find the bot's own user, to tell its posts from others'",
        platform_permission: BOTS_INFO.scopes,
        why: "Slack asks it to read a bot's user",
        documented: &[],
        when: TOKEN,
        job: Job::Apart,
        calls: &[BOTS_INFO.call],
    },
    Permit {
        feature: "read its own posts back by their markers",
        platform_permission: HISTORY,
        why: "Slack asks it to read a channel's messages and a thread's replies",
        documented: &[],
        when: TOKEN,
        job: Job::Apart,
        calls: &[CONVERSATIONS_HISTORY.call, CONVERSATIONS_REPLIES.call],
    },
    Permit {
        feature: "pin a route's post and unpin the one before",
        platform_permission: PINS_ADD.scopes,
        why: "Slack asks it to pin or unpin a message",
        documented: &[],
        when: When::All(&[TOKEN, PINS]),
        job: Job::Apart,
        calls: &[PINS_ADD.call, PINS_REMOVE.call],
    },
    Permit {
        feature: "find the post a route pinned before",
        platform_permission: PINS_LIST.scopes,
        why: "Slack asks it to read a channel's pins",
        documented: &[],
        when: When::All(&[TOKEN, PINS]),
        job: Job::Apart,
        calls: &[PINS_LIST.call],
    },
    Permit {
        feature: "check who may read a private route's channel",
        platform_permission: CONVERSATIONS_INFO.scopes,
        why: "Slack asks it to read whether a channel is private and whom it is shared with",
        documented: &[],
        when: When::All(&[TOKEN, When::Set("private")]),
        job: Job::Apart,
        calls: &[CONVERSATIONS_INFO.call],
    },
    Permit {
        feature: "answer a command or a press",
        platform_permission: &[],
        why: "Slack's response URL is the answer's own credential",
        documented: &[],
        when: When::Set("interactions"),
        job: Job::Apart,
        calls: &[SECRET],
    },
    Permit {
        feature: "take commands and presses over Socket Mode",
        platform_permission: APPS_CONNECTIONS_OPEN.scopes,
        why: "Slack asks the app-level token to open a connection",
        documented: &[],
        when: When::Is("interactions.via", "socket"),
        job: Job::Apart,
        calls: &[APPS_CONNECTIONS_OPEN.call],
    },
];

/// The hosts a Slack destination calls.
pub(crate) const HOSTS: &[Host] = &[
    Host {
        origin: "https://{domain=slack.com}/api",
        when: TOKEN,
    },
    Host {
        origin: "https://hooks.{domain=slack.com}",
        when: When::Set("webhook"),
    },
    Host {
        origin: "https://hooks.{domain=slack.com}",
        when: When::Set("interactions"),
    },
    Host {
        origin: "{api}",
        when: When::Set("api"),
    },
    Host {
        origin: "the Socket Mode address Slack answers, under {domain=slack.com}",
        when: When::Is("interactions.via", "socket"),
    },
];

/// What a Slack destination's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "the bot token as `Authorization: Bearer`; a webhook's or a response URL's own secret in its URL",
    "each post's blocks: its title, its text, its links, its buttons and the `<@user>` mentions of the route's subscribers and of the person its event names",
    "with a bot token, each post's route and marker as its `metadata`",
    "`team_id` on every call where `team` is set",
];

/// The scope its slash command needs.
const COMMANDS: &str = "commands";

/// The bot scopes the app manifest asks for: every method's, and the slash
/// command's, each once and in order.
pub(crate) fn bot_scopes() -> Vec<&'static str> {
    let mut scopes: Vec<&str> = METHODS
        .iter()
        .flat_map(|method| method.scopes.iter().copied())
        .chain([COMMANDS])
        .collect();
    scopes.sort_unstable();
    scopes.dedup();
    scopes
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use herald_kinds::declares;
    use herald_testing::{requested, unwritten};

    use super::*;

    #[test]
    fn every_method_herald_calls_is_declared_with_its_scopes_and_nothing_else_is() {
        let methods: BTreeSet<_> = METHODS
            .iter()
            .chain([&APPS_CONNECTIONS_OPEN])
            .map(|method| method.call.path)
            .collect();
        let declared: BTreeSet<_> = PERMITS
            .iter()
            .flat_map(|permit| permit.calls)
            .filter(|call| call.path != SECRET_URL)
            .map(|call| call.path)
            .collect();
        assert_eq!(declared, methods);
        for permit in PERMITS {
            let mut scopes: Vec<&str> = permit
                .calls
                .iter()
                .filter_map(|call| {
                    METHODS
                        .iter()
                        .chain([&APPS_CONNECTIONS_OPEN])
                        .find(|method| method.call == *call)
                })
                .flat_map(|method| method.scopes.iter().copied())
                .collect();
            scopes.sort_unstable();
            scopes.dedup();
            let mut granted = permit.platform_permission.to_vec();
            granted.sort_unstable();
            assert_eq!(granted, scopes, "{}", permit.feature);
        }
    }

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

    #[test]
    fn the_manifest_asks_for_every_scope_each_method_needs_once() {
        assert_eq!(
            bot_scopes(),
            [
                "channels:history",
                "channels:read",
                "chat:write",
                "commands",
                "groups:history",
                "groups:read",
                "pins:read",
                "pins:write",
                "users:read",
            ]
        );
    }
}
