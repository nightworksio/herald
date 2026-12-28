use herald_kinds::{Call, Host, Job, Permit, When};
use lunarlight_http::Method;

/// What a crates.io source may do (ADR-0100).
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "read a crate's versions",
        platform_permission: &[],
        why: UNCREDENTIALED,
        documented: &[],
        when: When::Set("package"),
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/api/v1/crates/{}/versions",
        }],
    },
    Permit {
        feature: "find an owner and list its crates",
        platform_permission: &[],
        why: UNCREDENTIALED,
        documented: &[],
        when: When::Set("owner"),
        job: Job::Apart,
        calls: &[
            Call {
                method: Method::Get,
                path: "/api/v1/users/{}",
            },
            Call {
                method: Method::Get,
                path: "/api/v1/teams/{}",
            },
            Call {
                method: Method::Get,
                path: "/api/v1/crates",
            },
        ],
    },
];

/// Why crates.io is read with no permission.
const UNCREDENTIALED: &str = "herald sends crates.io no credential";

/// The hosts a crates.io source calls.
pub(crate) const HOSTS: &[Host] = &[Host {
    origin: "{api=https://crates.io/api/v1}",
    when: When::Always,
}];

/// What a crates.io source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "`Accept: application/json` and herald's `User-Agent`",
    "`If-None-Match` and `If-Modified-Since` from the last answer",
];
