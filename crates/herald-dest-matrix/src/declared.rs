//! What a Matrix destination may do in its rooms (ADR-0100).

use herald_kinds::{Call, Host, Job, PINS, Permit, When, call};
use lunarlight_http::Method;

const SEND: Call = call(
    Method::Put,
    "/_matrix/client/v3/rooms/{}/send/m.room.message/{}",
);
const PINNED: &str = "/_matrix/client/v3/rooms/{}/state/m.room.pinned_events";
const WHOAMI: Call = call(Method::Get, "/_matrix/client/v3/account/whoami");
const EVENT: Call = call(Method::Get, "/_matrix/client/v3/rooms/{}/event/{}");

/// What a Matrix destination may do.
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "post each announcement, its further parts and an action's line, and edit its own posts",
        platform_permission: &[
            "the power level `events[\"m.room.message\"]`, else `events_default`",
        ],
        why: "a room takes a message event from a member whose power level reaches the level set for it; an edit must come from the post's sender",
        documented: &[
            "https://spec.matrix.org/latest/client-server-api/#mroompower_levels",
            "https://spec.matrix.org/latest/client-server-api/#validity-of-replacement-events",
        ],
        when: When::Always,
        job: Job::Apart,
        calls: &[SEND],
    },
    Permit {
        feature: "pin each announcement and unpin the route's earlier one",
        platform_permission: &[
            "the power level `events[\"m.room.pinned_events\"]`, else `state_default`",
        ],
        why: "a room takes a state event from a member whose power level reaches the level set for it",
        documented: &[
            "https://spec.matrix.org/latest/client-server-api/#mroompinned_events",
            "https://spec.matrix.org/latest/client-server-api/#put_matrixclientv3roomsroomidstateeventtypestatekey",
        ],
        when: PINS,
        job: Job::Apart,
        calls: &[call(Method::Put, PINNED)],
    },
    Permit {
        feature: "redact its own posts",
        platform_permission: &[
            "the power level `events[\"m.room.redaction\"]`, else `events_default`",
        ],
        why: "a room takes a redaction of a member's own event at the level set for redactions",
        documented: &[
            "https://spec.matrix.org/latest/client-server-api/#put_matrixclientv3roomsroomidredacteventidtxnid",
        ],
        when: When::Always,
        job: Job::Apart,
        calls: &[call(
            Method::Put,
            "/_matrix/client/v3/rooms/{}/redact/{}/{}",
        )],
    },
    Permit {
        feature: "read the room's pins, join rules, history visibility, power levels and messages, and its own posts, by their markers and for doctor",
        platform_permission: &["room membership"],
        why: "a homeserver answers a room's state, messages and events to its members",
        documented: &[
            "https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3roomsroomidstateeventtypestatekey",
            "https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3roomsroomidmessages",
            "https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3roomsroomideventeventid",
        ],
        when: When::Always,
        job: Job::Apart,
        calls: &[
            call(Method::Get, PINNED),
            call(Method::Get, "/_matrix/client/v3/rooms/{}/state/*"),
            call(Method::Get, "/_matrix/client/v3/rooms/{}/messages"),
            EVENT,
        ],
    },
    Permit {
        feature: "name its own user, and take presses by sync",
        platform_permission: &[],
        why: "a homeserver answers who a token is, and syncs it, with no more",
        documented: &[
            "https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3accountwhoami",
            "https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3sync",
        ],
        when: When::Always,
        job: Job::Apart,
        calls: &[WHOAMI, call(Method::Get, "/_matrix/client/v3/sync")],
    },
    Permit {
        feature: "answer a command or a press as the application service's user",
        platform_permission: &["the registration's `as_token`"],
        why: "a homeserver lets an application service act as a user in its namespaces, who then needs the room's power level as above",
        documented: &[
            "https://spec.matrix.org/latest/application-service-api/#registration",
            "https://spec.matrix.org/latest/application-service-api/#identity-assertion",
        ],
        when: When::Set("interactions"),
        job: Job::Apart,
        calls: &[SEND, WHOAMI, EVENT],
    },
];

/// The hosts a Matrix destination calls.
pub(crate) const HOSTS: &[Host] = &[Host {
    origin: "{homeserver}",
    when: When::Always,
}];

/// What a Matrix destination's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "the token, or the application service's token for its answers, as `Authorization: Bearer`, and herald's `User-Agent`",
    "each post's text and HTML, the user ids of the route's subscribers and of the person its event names that it mentions, and its route and marker",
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
