use herald_kinds::{Call, Host, Job, Permit, UNDOCUMENTED, When};
use lunarlight_http::Method;

/// What an npm source may do (ADR-0100).
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "read a package's versions",
        platform_permission: &[],
        why: "the registry serves a public package's metadata with no credential",
        documented: &["https://github.com/npm/registry/blob/main/docs/REGISTRY-API.md#getpackage"],
        when: When::Set("package"),
        job: Job::Apart,
        calls: &[PACKAGE],
    },
    Permit {
        feature: "read a private package's versions",
        platform_permission: &["Packages and scopes: Read-only"],
        why: "the registry serves a private package to a granular access token that may read it",
        documented: &[
            "https://docs.npmjs.com/creating-and-viewing-access-tokens#creating-granular-access-tokens-on-the-website",
            "https://docs.npmjs.com/using-private-packages-in-a-ci-cd-workflow#create-a-new-access-token",
        ],
        when: When::All(&[When::Set("package"), When::Set("token")]),
        job: Job::Apart,
        calls: &[PACKAGE],
    },
    Permit {
        feature: "list a scope's packages",
        platform_permission: &[UNDOCUMENTED],
        why: "npm's pages name no permission for listing an organization's packages",
        documented: &[
            "https://github.com/npm/registry/blob/main/docs/REGISTRY-API.md",
            "https://docs.npmjs.com/about-access-tokens",
        ],
        when: When::Set("scope"),
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/-/org/{}/package",
        }],
    },
];

/// A package's metadata.
const PACKAGE: Call = Call {
    method: Method::Get,
    path: "/{}",
};

/// The hosts an npm source calls.
pub(crate) const HOSTS: &[Host] = &[Host {
    origin: "{api=https://registry.npmjs.org}",
    when: When::Always,
}];

/// What an npm source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "`token`, where set, as `Authorization: Bearer`",
    "`Accept: application/json` and herald's `User-Agent`",
    "`If-None-Match` and `If-Modified-Since` from the last answer",
];
