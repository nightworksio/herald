//! What a Forgejo source may do (ADR-0100).

use herald_kinds::{Host, Job, Permit, When};
use lunarlight_http::Method;

use super::{
    BASE, CAPACITY, CODEOWNERS, FILES, HEADER, HERALD_RUNS, ISSUE_ROWS, ISSUES, MERGE_QUEUE,
    MILESTONES, OWNER, OWNER_VIEW, PACKAGES, PULLS, RELEASES, RUNS, TAGS, TEAMS, VIEW, call,
};

const SCOPES: &str = "https://forgejo.org/docs/latest/user/authentication/token-scope/";
const ROUTES: &str = "https://codeberg.org/swagger.v1.json";
const REPOSITORY: &[&str] = &["`read:repository`"];
const ISSUE: &[&str] = &["`read:issue`"];
const ORGANIZATION: &[&str] = &["`read:organization`, on a token for every repository"];
const SCOPE_WHY: &str = "Forgejo's token scope page maps each route under /repos to `repository`, and a GET to its read scope";
const ISSUE_WHY: &str = "Forgejo's token scope page maps issues, their timelines, milestones and the issue search to `issue`";

/// What a Forgejo source may do.
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "read the repository and each member's",
        platform_permission: REPOSITORY,
        why: SCOPE_WHY,
        documented: &[SCOPES, ROUTES],
        when: When::Always,
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v1/repos/{}/{}")],
    },
    Permit {
        feature: "read its releases, by tag for `herald release`",
        platform_permission: REPOSITORY,
        why: SCOPE_WHY,
        documented: &[SCOPES, ROUTES],
        when: RELEASES,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/repos/{}/{}/releases"),
            call(Method::Get, "/api/v1/repos/{}/{}/releases/tags/*"),
        ],
    },
    Permit {
        feature: "list its tags and read each annotated one",
        platform_permission: REPOSITORY,
        why: SCOPE_WHY,
        documented: &[SCOPES, ROUTES],
        when: TAGS,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/repos/{}/{}/tags"),
            call(Method::Get, "/api/v1/repos/{}/{}/git/tags/{}"),
        ],
    },
    Permit {
        feature: "read its workflow runs, and the tasks a view's capacity overview counts",
        platform_permission: REPOSITORY,
        why: SCOPE_WHY,
        documented: &[SCOPES, ROUTES],
        when: When::Any(&[RUNS, CAPACITY]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/repos/{}/{}/actions/runs"),
            call(Method::Get, "/api/v1/repos/{}/{}/actions/tasks"),
        ],
    },
    Permit {
        feature: "list its pull requests, read one, its files and reviews, and the combined status on a head",
        platform_permission: REPOSITORY,
        why: SCOPE_WHY,
        documented: &[SCOPES, ROUTES],
        when: When::Any(&[PULLS, VIEW, BASE, MERGE_QUEUE]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/repos/{}/{}/pulls"),
            call(Method::Get, "/api/v1/repos/{}/{}/pulls/{}"),
            call(Method::Get, "/api/v1/repos/{}/{}/pulls/{}/reviews"),
            call(Method::Get, "/api/v1/repos/{}/{}/commits/{}/status"),
        ],
    },
    Permit {
        feature: "read the files a view's pull requests change, for conflicts and areas",
        platform_permission: REPOSITORY,
        why: SCOPE_WHY,
        documented: &[SCOPES, ROUTES],
        when: FILES,
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v1/repos/{}/{}/pulls/{}/files")],
    },
    Permit {
        feature: "read a member file naming the owner's members, and a CODEOWNERS file",
        platform_permission: REPOSITORY,
        why: SCOPE_WHY,
        documented: &[SCOPES, ROUTES],
        when: When::Any(&[When::Set("members"), CODEOWNERS]),
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v1/repos/{}/{}/raw/*")],
    },
    Permit {
        feature: "list its issues, and a view release's milestone issues",
        platform_permission: ISSUE,
        why: ISSUE_WHY,
        documented: &[SCOPES, ROUTES],
        when: When::Any(&[ISSUES, ISSUE_ROWS]),
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v1/repos/{}/{}/issues")],
    },
    Permit {
        feature: "read its milestones, and a view release's milestone header",
        platform_permission: ISSUE,
        why: ISSUE_WHY,
        documented: &[SCOPES, ROUTES],
        when: When::Any(&[MILESTONES, HEADER, ISSUE_ROWS]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/repos/{}/{}/milestones"),
            call(Method::Get, "/api/v1/repos/{}/{}/milestones/{}"),
        ],
    },
    Permit {
        feature: "search the owner's open pull requests for an owner view",
        platform_permission: ISSUE,
        why: ISSUE_WHY,
        documented: &[SCOPES, ROUTES],
        when: OWNER_VIEW,
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v1/repos/issues/search")],
    },
    Permit {
        feature: "list the owner's packages",
        platform_permission: &["`read:package`, on a token for every repository"],
        why: "Forgejo's token scope page maps packages to `package`, which a token for some repositories alone cannot hold",
        documented: &[SCOPES, ROUTES],
        when: PACKAGES,
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v1/packages/{}")],
    },
    Permit {
        feature: "list an organization's repositories and read its activity feed",
        platform_permission: ORGANIZATION,
        why: "Forgejo's token scope page maps organizations to `organization`, which a token for some repositories alone cannot hold",
        documented: &[SCOPES, ROUTES],
        when: OWNER,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/orgs/{}/repos"),
            call(Method::Get, "/api/v1/orgs/{}/activities/feeds"),
        ],
    },
    Permit {
        feature: "list a user's repositories and read their activity feed",
        platform_permission: &["`read:user`, on a token for every repository"],
        why: "Forgejo's token scope page maps users to `user`, which a token for some repositories alone cannot hold; a site administrator may read any user's feed",
        documented: &[SCOPES, ROUTES],
        when: OWNER,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/users/{}/repos"),
            call(Method::Get, "/api/v1/users/{}/activities/feeds"),
        ],
    },
    Permit {
        feature: "read the organization's teams and their members, for `teams = \"forge\"`",
        platform_permission: ORGANIZATION,
        why: "Forgejo's token scope page maps teams to `organization`",
        documented: &[SCOPES, ROUTES],
        when: TEAMS,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/orgs/{}/teams"),
            call(Method::Get, "/api/v1/teams/{}/members"),
        ],
    },
    Permit {
        feature: "read the branches, commits, comments and timelines a merge queue proves pull requests with",
        platform_permission: &["`read:repository` and `read:issue`"],
        why: "Forgejo's token scope page maps branches and commits to `repository`, and comments and timelines to `issue`",
        documented: &[SCOPES, ROUTES],
        when: MERGE_QUEUE,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v1/repos/{}/{}/branches/{}"),
            call(Method::Get, "/api/v1/repos/{}/{}/git/commits/{}"),
            call(Method::Get, "/api/v1/repos/{}/{}/issues/{}/comments"),
            call(Method::Get, "/api/v1/repos/{}/{}/issues/{}/timeline"),
        ],
    },
    Permit {
        feature: "read the role of each person a merge queue meets",
        platform_permission: &[
            "`read:repository`, of a repository administrator, on a token for every repository",
        ],
        why: "Forgejo's token scope page says reading another user's permission needs a repository or site administrator, which a token for some repositories alone or for public ones alone loses",
        documented: &[
            "https://forgejo.org/docs/latest/user/authentication/token-scope/#administrator-capabilities",
            ROUTES,
        ],
        when: MERGE_QUEUE,
        job: Job::Apart,
        calls: &[call(
            Method::Get,
            "/api/v1/repos/{}/{}/collaborators/{}/permission",
        )],
    },
    Permit {
        feature: "update a pull request from its base and merge it, for herald's own queue",
        platform_permission: &["`write:repository`, with the Write role or above to merge"],
        why: "Forgejo's token scope page maps POST routes under /repos to `write:repository`; its collaborator table lets the Write role merge and has no row for updating a pull request",
        documented: &[
            SCOPES,
            ROUTES,
            "https://forgejo.org/docs/latest/user/collaboration/repo-permissions/#collaborators",
        ],
        when: HERALD_RUNS,
        job: Job::Apart,
        calls: &[
            call(Method::Post, "/api/v1/repos/{}/{}/pulls/{}/update"),
            call(Method::Post, "/api/v1/repos/{}/{}/pulls/{}/merge"),
        ],
    },
];

/// Where a Forgejo source calls.
pub(crate) const HOSTS: &[Host] = &[Host {
    origin: "{api=https://codeberg.org/api/v1}",
    when: When::Always,
}];

/// What a Forgejo source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "the token as `Authorization: token`, `Accept: application/json` and herald's `User-Agent`",
    "the repository's or owner's name, and a pull request's, tag's or run's number or name, in the path",
    "the validators Forgejo last answered, so an unchanged answer costs nothing",
    "a pull request's head commit and merge method, where herald merges it",
];
