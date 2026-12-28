use herald_kinds::{Call, Host, Job, Permit, When};
use lunarlight_http::Method;

pub(crate) use lunarlight_registry::OFFICIAL;

/// The most of a namespace's repositories Docker Hub lists to a request
/// without a sign-in: a page past them is refused.
pub(crate) const ANONYMOUS_LISTED: u64 = 100;

/// What doctor says of a namespace source without a sign-in.
pub(crate) const ANONYMOUS_NOTE: &str = "Docker Hub lists at most 100 of a namespace's repositories without a sign-in, so a namespace holding more fails its listing until the source gives username and token; herald doctor --online counts them.";

/// The registry host Docker Hub's images are named on, which their
/// identities share with any other source of the image (ADR-0035).
pub(crate) const REGISTRY: &str = "docker.io";

/// `name` as an event's project, an official image's without its namespace.
pub(crate) fn project(name: &str) -> &str {
    match name.split_once('/') {
        Some((OFFICIAL, image)) => image,
        _ => name,
    }
}

/// What a Docker Hub source may do (ADR-0100).
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "exchange `username` and `token` for a bearer token",
        platform_permission: &[],
        why: "Docker Hub issues a bearer token to a valid personal access token",
        documented: &["https://docs.docker.com/reference/api/hub/latest/"],
        when: When::Set("token"),
        job: Job::Apart,
        calls: &[Call {
            method: Method::Post,
            path: "/v2/auth/token",
        }],
    },
    Permit {
        feature: "read a repository's tags",
        platform_permission: &["Repo Public Read-only", "Repo Read-only"],
        why: "Docker Hub reads a public repository's tags to a token that may read public repositories, and a private one's to a token that may read it",
        documented: &[
            "https://docs.docker.com/security/access-tokens/reference/#personal-access-token-permissions",
            "https://docs.docker.com/reference/api/hub/latest/",
        ],
        when: When::Set("package"),
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/v2/namespaces/{}/repositories/{}/tags",
        }],
    },
    Permit {
        feature: "list a namespace's repositories",
        platform_permission: &["Repo Public Read-only", "Repo Read-only"],
        why: "Docker Hub lists at most 100 of a namespace's public repositories with no credential, all of them to a token that may read public repositories, and private ones to a token that may read them",
        documented: &[
            "https://docs.docker.com/reference/api/hub/latest/",
            "https://docs.docker.com/security/access-tokens/reference/#personal-access-token-permissions",
        ],
        when: When::Set("namespace"),
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/v2/namespaces/{}/repositories",
        }],
    },
];

/// The hosts a Docker Hub source calls.
pub(crate) const HOSTS: &[Host] = &[Host {
    origin: "{api=https://hub.docker.com/v2}",
    when: When::Always,
}];

/// What a Docker Hub source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "`username` and `token` in the sealed body of the exchange, then the bearer token it issued",
    "`Accept: application/json` and herald's `User-Agent`",
    "`If-None-Match` and `If-Modified-Since` from the last answer",
];
