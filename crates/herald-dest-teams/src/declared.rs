//! What a Microsoft Teams destination may do (ADR-0100).

use herald_kinds::{Host, Job, Permit, SECRET_URL, When, call};
use lunarlight_http::Method;

const BOT: When = When::Set("app_id");
const PUBLIC: When = When::Any(&[When::Unset("cloud"), When::Is("cloud", "public")]);
const GOVERNMENT: When = When::Any(&[When::Is("cloud", "gcc-high"), When::Is("cloud", "dod")]);
const ACTIVITIES: &str = "/teams/v3/conversations/{}/activities";
const ACTIVITY: &str = "/teams/v3/conversations/{}/activities/{}";
const AUTHENTICATION: &str = "https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication?view=azure-bot-service-4.0";
const REFERENCE: &str = "https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-api-reference#request-headers";
const PROACTIVE: &str = "https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/send-proactive-messages";

/// What a Microsoft Teams destination may do.
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "post each announcement and its further parts through a Workflows webhook",
        platform_permission: &[
            "a \"When a Teams webhook request is received\" trigger that lets anyone trigger it",
        ],
        why: "herald sends the URL alone, and the trigger's other choices need an authentication token with each request",
        documented: &["https://learn.microsoft.com/en-us/connectors/teams/#parameters"],
        when: When::Set("webhook"),
        job: Job::Apart,
        calls: &[call(Method::Post, SECRET_URL)],
    },
    Permit {
        feature: "sign the bot in",
        platform_permission: &[
            "a client secret of the bot's app registration, signing in under its own tenant, or under its cloud's Bot Framework tenant with `registration = \"multi-tenant\"`",
        ],
        why: "the sign-in service gives a bot its token for the Bot Framework's scope by the client credentials grant",
        documented: &[
            AUTHENTICATION,
            "https://learn.microsoft.com/en-us/azure/bot-service/bot-service-quickstart-registration?view=azure-bot-service-4.0",
        ],
        when: BOT,
        job: Job::Apart,
        calls: &[call(Method::Post, "/{}/oauth2/v2.0/token")],
    },
    Permit {
        feature: "post each announcement, its further parts and an action's line, and edit or delete its own posts",
        platform_permission: &["the bot's app installed in the channel's team or in the chat"],
        why: "a bot posts in a team or group chat only once its app is installed there, and updates or deletes only its own messages",
        documented: &[
            REFERENCE,
            PROACTIVE,
            "https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/update-and-delete-bot-messages#update-and-delete-messages-sent-from-agent",
        ],
        when: BOT,
        job: Job::Apart,
        calls: &[
            call(Method::Post, ACTIVITIES),
            call(Method::Put, ACTIVITY),
            call(Method::Delete, ACTIVITY),
        ],
    },
    Permit {
        feature: "reply in its post's thread with each further part and an action's line",
        platform_permission: &["the bot's app installed in the channel's team or in the chat"],
        why: "a reply in a thread is posted to `replyChains` with the bot's token, which Microsoft marks as a preview",
        documented: &[
            "https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/agent-chat-threads#send-an-in-thread-reply",
        ],
        when: When::All(&[
            BOT,
            When::Any(&[
                When::Set("threads"),
                When::All(&[When::Set("act"), When::Is("act_line", "thread")]),
            ]),
        ]),
        job: Job::Apart,
        calls: &[call(
            Method::Post,
            "/teams/v3/conversations/{}/replyChains/{}",
        )],
    },
    Permit {
        feature: "answer a command or a press where Teams posted it",
        platform_permission: &["the bot's app installed where the command or press was given"],
        why: "the bot answers an activity at the service URL the activity names, with its token",
        documented: &[REFERENCE, PROACTIVE],
        when: When::Set("interactions"),
        job: Job::Apart,
        calls: &[call(Method::Post, "/*/v3/conversations/{}/activities/{}")],
    },
    Permit {
        feature: "check each token vouching for what Teams posts to the bot",
        platform_permission: &[],
        why: "the Bot Framework's metadata document is at a static URL and names the key set its tokens are signed with; both are read with no credential",
        documented: &[AUTHENTICATION],
        when: When::Set("interactions"),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/v1/.well-known/openidconfiguration"),
            call(Method::Get, "/v1/.well-known/keys"),
        ],
    },
];

/// The hosts a Microsoft Teams destination calls.
pub(crate) const HOSTS: &[Host] = &[
    Host {
        origin: "the webhook's URL",
        when: When::Set("webhook"),
    },
    Host {
        origin: "{login=https://login.microsoftonline.com}",
        when: When::All(&[BOT, PUBLIC]),
    },
    Host {
        origin: "{login=https://login.microsoftonline.us}",
        when: When::All(&[BOT, GOVERNMENT]),
    },
    Host {
        origin: "{service=https://smba.trafficmanager.net/teams/}",
        when: When::All(&[BOT, PUBLIC]),
    },
    Host {
        origin: "{service=https://smba.infra.gov.teams.microsoft.us/teams}",
        when: When::All(&[BOT, When::Is("cloud", "gcc-high")]),
    },
    Host {
        origin: "{service=https://smba.infra.dod.teams.microsoft.us/teams}",
        when: When::All(&[BOT, When::Is("cloud", "dod")]),
    },
    Host {
        origin: "the service URL each activity names, on the origin of `service`",
        when: When::Set("interactions"),
    },
    Host {
        origin: "{openid=https://login.botframework.com/v1/.well-known/openidconfiguration}, and the key set it names on its origin",
        when: When::All(&[When::Set("interactions"), PUBLIC]),
    },
    Host {
        origin: "{openid=https://login.botframework.azure.us/v1/.well-known/openidconfiguration}, and the key set it names on its origin",
        when: When::All(&[When::Set("interactions"), GOVERNMENT]),
    },
];

/// What a Microsoft Teams destination's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "the webhook's URL, which is its credential, and each post's Adaptive Card",
    "the bot's app id and client secret, to the sign-in service alone; the token it answers as `Authorization: Bearer`, to the service URL's origin alone; and herald's `User-Agent`",
    "each post's Adaptive Card, the Microsoft Entra object ids of the route's subscribers and of the person its event names that it mentions, the person's `[people]` name as their mention's label, and its conversation id",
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
            unwritten(
                paths,
                &[
                    &crate_dir.join("src"),
                    &crate_dir.join("../herald-oauth/src")
                ]
            )
            .unwrap(),
            Vec::<String>::new()
        );
    }
}
