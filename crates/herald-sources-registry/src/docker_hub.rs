use herald_core::{Visibility, unreserved};
use herald_kinds::{Call, Host, Job, Permit, When};
use herald_ports::Answered as _;
use herald_wire::back::Stamp;
use herald_wire::{SourceError, read};
use jiff::Timestamp;
use lunarlight_http::Method;
use serde::Deserialize;

use crate::namespace::Page;
use crate::options::TagOrdering;
use crate::package::{Api, RegistryVersion};

pub(crate) const API: Api = Api {
    url: "https://hub.docker.com/v2",
    limit: herald_wire::PARSE_LIMIT,
    versions: "Docker Hub's tags",
};

/// The most of an exchange's answer read: a token and little else.
pub(crate) const TOKEN_ANSWER: usize = 65_536;

#[derive(Deserialize)]
struct Exchanged {
    access_token: String,
}

/// The access token Docker Hub answered an exchange with, where it
/// answered one.
pub(crate) fn exchanged(response: &lunarlight_http::Response) -> Option<String> {
    response
        .succeeded()
        .then(|| serde_json::from_slice::<Exchanged>(response.whole()).ok())
        .flatten()
        .map(|exchanged| exchanged.access_token)
        .filter(|token| !token.is_empty())
}

/// What Docker Hub's listing of a namespace's repositories is called.
pub(crate) const REPOSITORIES: &str = "Docker Hub's repositories of a namespace";

/// The most of a namespace's repositories Docker Hub lists to a request
/// without a sign-in: a page past them is refused.
pub(crate) const ANONYMOUS_LISTED: usize = 100;

/// What doctor says of a namespace source without a sign-in.
pub(crate) const ANONYMOUS_NOTE: &str = "Docker Hub lists at most 100 of a namespace's repositories without a sign-in, so a namespace holding more fails its listing until the source gives username and token; herald doctor --online counts them.";

#[derive(Deserialize)]
struct Repositories {
    results: Vec<Repository>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Counted {
    count: usize,
}

/// How many repositories the namespace whose listing's page is `body`
/// holds, as the page says.
///
/// # Errors
///
/// Where the page says no count.
pub(crate) fn counted(limit: usize, body: &[u8]) -> Result<usize, SourceError> {
    read::<Counted>(REPOSITORIES, limit, body).map(|counted| counted.count)
}

#[derive(Deserialize)]
struct Repository {
    name: String,
    namespace: String,
    is_private: bool,
}

/// The registry host Docker Hub's images are named on, which their
/// identities share with any other source of the image (ADR-0035).
pub(crate) const REGISTRY: &str = "docker.io";

/// The namespace of Docker Hub's official images.
pub(crate) const OFFICIAL: &str = "library";

#[derive(Deserialize)]
struct Tags {
    results: Vec<Tag>,
}

/// The page after one of a repository's tags, as Docker Hub names it.
#[derive(Deserialize)]
struct Paged {
    next: Option<String>,
}

/// Where a page of a repository's tags, listed the most recently pushed
/// first, writes when each was pushed (ADR-0128).
pub(crate) const STAMP: Stamp = Stamp::under(&["results"], "last_updated");

/// The URL of the page of tags after `body`, a page of them parsed within
/// `limit` bytes, where it names one.
pub(crate) fn next(limit: usize, body: &[u8]) -> Option<String> {
    read::<Paged>(API.versions, limit, body).ok()?.next
}

#[derive(Deserialize)]
struct Tag {
    name: String,
    #[serde(rename = "tag_last_pushed")]
    pushed: Option<Timestamp>,
    #[serde(rename = "last_updated")]
    updated: Option<Timestamp>,
}

fn split(name: &str) -> (&str, &str) {
    name.split_once('/').unwrap_or((OFFICIAL, name))
}

pub(crate) fn namespace(name: &str) -> &str {
    split(name).0
}

pub(crate) fn project(name: &str) -> &str {
    match split(name) {
        (OFFICIAL, image) => image,
        _ => name,
    }
}

pub(crate) fn path(name: &str, page: usize, ordering: TagOrdering) -> String {
    let (namespace, repository) = split(name);
    format!(
        "/namespaces/{}/repositories/{}/tags?page_size={page}&ordering={}",
        unreserved(namespace),
        unreserved(repository),
        ordering.as_str()
    )
}

pub(crate) fn page(name: &str, tag: &str) -> String {
    match split(name) {
        (OFFICIAL, image) => format!("https://hub.docker.com/_/{image}/tags?name={tag}"),
        _ => format!("https://hub.docker.com/r/{name}/tags?name={tag}"),
    }
}

/// Each tag with the time it was last pushed.
pub(crate) fn found(
    api: &Api,
    limit: usize,
    body: &[u8],
) -> Result<Vec<RegistryVersion>, SourceError> {
    let tags: Tags = read(api.versions, limit, body)?;
    Ok(tags
        .results
        .into_iter()
        .filter_map(|tag| {
            tag.pushed.or(tag.updated).map(|published| RegistryVersion {
                version: tag.name,
                published,
            })
        })
        .collect())
}

/// The path of page `number` of `namespace`'s repositories, `page` to a
/// page.
pub(crate) fn repositories_path(namespace: &str, page: usize, number: usize) -> String {
    format!(
        "/namespaces/{}/repositories?page_size={page}&page={number}",
        unreserved(namespace)
    )
}

/// The repositories a page of `namespace`'s listing names, each with who
/// may see it.
///
/// # Errors
///
/// Where the page names a repository of another namespace, which no
/// listing of `namespace` holds.
pub(crate) fn repositories(
    limit: usize,
    namespace: &str,
    body: &[u8],
) -> Result<Page, SourceError> {
    let repositories: Repositories = read(REPOSITORIES, limit, body)?;
    if let Some(foreign) = repositories
        .results
        .iter()
        .find(|repository| !repository.namespace.eq_ignore_ascii_case(namespace))
    {
        return Err(SourceError::Unreadable {
            what: REPOSITORIES,
            reason: format!(
                "it names {}/{}, outside the namespace {namespace}; check that api lists Docker Hub's namespaces",
                foreign.namespace, foreign.name
            ),
        });
    }
    Ok(Page {
        packages: repositories
            .results
            .into_iter()
            .map(|repository| {
                let visibility = if repository.is_private {
                    Visibility::Private
                } else {
                    Visibility::Public
                };
                (
                    format!("{}/{}", repository.namespace, repository.name),
                    Some(visibility),
                )
            })
            .collect(),
        more: repositories.next.is_some(),
    })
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
