//! What a Mastodon or ActivityPub destination may do at its server
//! (ADR-0100).

use herald_kinds::{Call, Host, Job, Permit, UNDOCUMENTED, When};
use lunarlight_http::Method;

const STATUS: &str = "/api/v1/statuses/{}";
const VERIFY_CREDENTIALS: Call = Call {
    method: Method::Get,
    path: "/api/v1/accounts/verify_credentials",
};

/// What a Mastodon destination may do.
pub(crate) const MASTODON_PERMITS: &[Permit] = &[
    Permit {
        feature: "post each announcement and its further parts, and edit and delete its own statuses",
        platform_permission: &["write:statuses"],
        why: "Mastodon asks it to post, edit or delete a status",
        documented: &[
            "https://docs.joinmastodon.org/methods/statuses/#create",
            "https://docs.joinmastodon.org/methods/statuses/#edit",
            "https://docs.joinmastodon.org/methods/statuses/#delete",
        ],
        when: When::Always,
        job: Job::Apart,
        calls: &[
            Call {
                method: Method::Post,
                path: "/api/v1/statuses",
            },
            Call {
                method: Method::Put,
                path: STATUS,
            },
            Call {
                method: Method::Delete,
                path: STATUS,
            },
        ],
    },
    Permit {
        feature: "read its own statuses back by their markers, private ones too",
        platform_permission: &["read:statuses"],
        why: "Mastodon shows an account's private statuses only with it",
        documented: &["https://docs.joinmastodon.org/methods/accounts/#statuses"],
        when: When::Always,
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/api/v1/accounts/{}/statuses",
        }],
    },
    Permit {
        feature: "find its own account, for its markers, a private route's audience check and doctor",
        platform_permission: &["profile", "read:accounts"],
        why: "Mastodon asks it to read the token's own account",
        documented: &["https://docs.joinmastodon.org/methods/accounts/#verify_credentials"],
        when: When::Always,
        job: Job::Apart,
        calls: &[VERIFY_CREDENTIALS],
    },
    Permit {
        feature: "read the server's limits, for doctor",
        platform_permission: &[],
        why: "Mastodon serves its instance's description to anyone",
        documented: &["https://docs.joinmastodon.org/methods/instance/#v2"],
        when: When::Always,
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/api/v2/instance",
        }],
    },
];

/// The hosts a Mastodon destination calls.
pub(crate) const MASTODON_HOSTS: &[Host] = &[Host {
    origin: "{server}",
    when: When::Always,
}];

/// What a Mastodon destination's requests carry.
pub(crate) const MASTODON_CARRIES: &[&str] = &[
    "the token as `Authorization: Bearer`, and herald's `User-Agent`",
    "each status: the title, the first part and the link holding the marker; its visibility, language and spoiler text, the status it replies to and an `Idempotency-Key`",
];

/// What an ActivityPub destination may do.
pub(crate) const ACTOR_PERMITS: &[Permit] = &[Permit {
    feature: "deliver each announcement's Create, Update and Delete to each follower's inbox, and answer each Follow",
    platform_permission: &[UNDOCUMENTED],
    why: "ActivityPub names no permission for posting to an inbox; the receiving server checks the request's HTTP signature",
    documented: &["https://www.w3.org/TR/activitypub/#delivery"],
    when: When::Always,
    job: Job::Apart,
    calls: &[Call {
        method: Method::Post,
        path: "/*",
    }],
}];

/// The hosts an ActivityPub destination calls.
pub(crate) const ACTOR_HOSTS: &[Host] = &[
    Host {
        origin: "each follower's inbox, on a public HTTPS host",
        when: When::Always,
    },
    Host {
        origin: "the key document an inbound signature names",
        when: When::Always,
    },
];

/// What an ActivityPub destination's requests carry.
pub(crate) const ACTOR_CARRIES: &[&str] = &[
    "the actor's RSA signature over the request, with its `Signature`, `Digest` and `Date` headers",
    "the announcement's Note, in a Create, Update or Delete activity, and an Accept or Reject of a Follow",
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
            let permits = if request.file.starts_with("deliveries") {
                ACTOR_PERMITS
            } else {
                MASTODON_PERMITS
            };
            assert!(
                declares(permits, &request.method, &request.path),
                "{} {} {}",
                request.file,
                request.method,
                request.path
            );
        }
        let paths = MASTODON_PERMITS
            .iter()
            .chain(ACTOR_PERMITS)
            .flat_map(|permit| permit.calls)
            .map(|call| call.path);
        assert_eq!(
            unwritten(paths, &[&crate_dir.join("src")]).unwrap(),
            Vec::<String>::new()
        );
    }
}
