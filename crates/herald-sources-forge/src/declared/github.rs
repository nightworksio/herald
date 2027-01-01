//! What a GitHub source may do (ADR-0100).

use herald_kinds::{Entry, Grant, Host, Job, JobPermission, Permit, UNDOCUMENTED, When};
use herald_wire::github_app::{MERGE_PERMISSIONS, RERUN_PERMISSIONS, UPDATE_PERMISSIONS};
use lunarlight_http::Method;

use super::{
    ADVISORIES, ALERTS, APP, APPROVE_SIGN_IN, BASE, CAPACITY, CODEOWNERS, DEPLOYMENTS, FILES,
    FLAKY, FORGE_RUNS, GHCR_PULLED_PACKAGES, HEADER, HERALD_RUNS, ISSUE_ROWS, ISSUES,
    LISTED_PACKAGES, MERGE_QUEUE, MILESTONES, OWNER, OWNER_VIEW, PACKAGES_JOB, PULLED_PACKAGES,
    PULLS, RELEASES, RETRIES, RUN, RUNS, SIGN_IN, TAGS, TEAMS, VIEW, WRITE_APP, WRITERS, call,
};

const RELEASE_DOCS: &str =
    "https://docs.github.com/en/rest/releases/releases#list-releases--fine-grained-access-tokens";
const GRAPHQL_DOCS: &str = "https://docs.github.com/en/graphql/guides/forming-calls-with-graphql#authenticating-with-graphql";
const CLASSIC: &str = "https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps#available-scopes";
const CONTENTS_READ: &[&str] = &["Contents: read"];
const METADATA_READ: &[&str] = &["Metadata: read"];
const PULLS_READ: &[&str] = &["Pull requests: read"];
const ACTIONS_READ: &[&str] = &[
    "Actions: read",
    "a classic token's `repo`, for a private repository",
];
const CHECKS_READ: &[&str] = &[
    "Checks: read, on a GitHub App token",
    "a classic token's `repo`, for a private repository",
];
const STATUSES_READ: &[&str] = &["Commit statuses: read"];
const ISSUES_OR_PULLS: &[&str] = &["Issues: read", "Pull requests: read"];
const PUBLIC_WHY: &str = "GitHub's endpoint boxes name it for private repositories; a public repository's reads need none";
const JWT: &[&str] = &["the App's JWT, signed with its private key"];
const CONTENTS_JOB: Grant = Grant::Entries(&[Entry::read(JobPermission::Contents)]);
const ACTIONS_JOB: Grant = Grant::Entries(&[Entry::read(JobPermission::Actions)]);
const CHECKS_JOB: Grant = Grant::Entries(&[Entry::read(JobPermission::Checks)]);
const STATUSES_JOB: Grant = Grant::Entries(&[Entry::read(JobPermission::Statuses)]);
const PULLS_JOB: Grant = Grant::Entries(&[Entry::read(JobPermission::PullRequests)]);
const ISSUES_OR_PULLS_JOB: Grant = Grant::Any(&[
    Entry::read(JobPermission::Issues),
    Entry::read(JobPermission::PullRequests),
]);
const METADATA_JOB: Grant = Grant::Unnamed(
    "a workflow's `permissions:` has no `metadata` key, and GitHub's pages do not say whether a job's token holds Metadata: read; a public repository's reads need none",
);
const GHCR_JOB: Grant = Grant::Entries(&[Entry::read(JobPermission::Packages)]);
const ADMINISTRATION_JOB: Grant = Grant::Cannot(
    "a workflow's `permissions:` has no `administration` key, so no entry grants a job's token Administration: read",
);
const BEYOND_JOB: Grant = Grant::Cannot(
    "GitHub limits a job's token's permissions to the repository that contains the workflow, so no entry grants it on the owner, its organization or its other repositories",
);
const SECRET_SCANNING_JOB: &str = "GitHub's `security-events` entry says secret scanning alerts cannot be read with it and need a GitHub App or a personal access token, and no other entry names them";
const GRAPHQL_JOB: &str = "GitHub's GraphQL guide says the data a query asks for decides the permissions it needs, and names none";
const CHECKS: When = When::All(&[RUN, When::Has("runs.from", "checks")]);
const EVERY_TOOL: When = When::Unset("alerts.tools");
const CODE_SCANNING: When = When::All(&[
    ALERTS,
    When::Any(&[EVERY_TOOL, When::Has("alerts.tools", "code-scanning")]),
]);
const DEPENDABOT: When = When::All(&[
    ALERTS,
    When::Any(&[EVERY_TOOL, When::Has("alerts.tools", "dependency-scanning")]),
]);
const SECRET_SCANNING: When = When::All(&[
    ALERTS,
    When::Any(&[EVERY_TOOL, When::Has("alerts.tools", "secret-scanning")]),
]);

/// When the status page signs a viewer in through the source.
const STATUS_SIGN_IN: When =
    When::Depends("the source being the one `[status] sign_in.source` names");

/// Why GitHub's packages API takes what it does, for a source listing an
/// owner's packages.
pub(crate) const PACKAGES_WHY: &str = "GitHub's packages pages say the REST API for packages takes a personal access token (classic) and package metadata needs `read:packages`; the endpoints' own boxes also list GitHub App tokens, needing no permission, and no fine-grained token, and the pages do not reconcile the two. GitHub's list of the endpoints a GitHub App installation token may call names an owner's packages and their versions, and a job's `GITHUB_TOKEN` is such a token, but no page names what it needs for them, and herald has not read them with one";

/// The pages [`PACKAGES_WHY`] reads.
pub(crate) const PACKAGES_DOCUMENTED: &[&str] = &[
    "https://docs.github.com/en/rest/packages/packages#about-github-packages",
    "https://docs.github.com/en/rest/packages/packages#list-packages-for-an-organization--fine-grained-access-tokens",
    "https://docs.github.com/en/rest/packages/packages#list-package-versions-for-a-package-owned-by-an-organization--fine-grained-access-tokens",
    "https://docs.github.com/en/packages/learn-github-packages/about-permissions-for-github-packages",
    "https://docs.github.com/en/rest/authentication/endpoints-available-for-github-app-installation-access-tokens",
    "https://docs.github.com/en/actions/concepts/security/github_token",
];

/// What a GitHub source may do.
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "read the repository, each member's, and its tags",
        platform_permission: METADATA_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/repos/repos#get-a-repository--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/repos/repos#list-repository-tags--fine-grained-access-tokens",
        ],
        when: When::Always,
        job: Job::Token(METADATA_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}"),
            call(Method::Get, "/repos/{}/{}/tags"),
        ],
    },
    Permit {
        feature: "read its releases, by tag for `herald release`",
        platform_permission: CONTENTS_READ,
        why: "GitHub's release boxes name Contents: read for a private repository; drafts are listed only to a token that may push",
        documented: &[
            RELEASE_DOCS,
            "https://docs.github.com/en/rest/releases/releases#get-a-release-by-tag-name--fine-grained-access-tokens",
        ],
        when: RELEASES,
        job: Job::Token(CONTENTS_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/releases"),
            call(Method::Get, "/repos/{}/{}/releases/tags/*"),
        ],
    },
    Permit {
        feature: "read each new tag's reference, its annotation and the commit it names",
        platform_permission: CONTENTS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/git/refs#get-a-reference--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/git/tags#get-a-tag--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/git/commits#get-a-commit-object--fine-grained-access-tokens",
        ],
        when: TAGS,
        job: Job::Token(CONTENTS_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/git/ref/tags/*"),
            call(Method::Get, "/repos/{}/{}/git/tags/{}"),
            call(Method::Get, "/repos/{}/{}/git/commits/{}"),
        ],
    },
    Permit {
        feature: "list the owner's packages of each type and each one's versions",
        platform_permission: &["a classic token's `read:packages`"],
        why: PACKAGES_WHY,
        documented: PACKAGES_DOCUMENTED,
        when: LISTED_PACKAGES,
        job: Job::Token(PACKAGES_JOB),
        calls: &[
            call(Method::Get, "/orgs/{}/packages"),
            call(Method::Get, "/users/{}/packages"),
            call(Method::Get, "/orgs/{}/packages/{}/{}/versions"),
            call(Method::Get, "/users/{}/packages/{}/{}/versions"),
        ],
    },
    Permit {
        feature: "read the tags of each image `packages` names, their manifests and config blobs, through the container registry",
        platform_permission: &[],
        why: "GitHub's container registry serves a public image to an anonymous pull, and herald asks a registry with no credential, for a token of the scope `repository:<owner>/<image>:pull`, where the source has no token or the registry is not ghcr.io",
        documented: &[
            "https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry",
            "https://distribution.github.io/distribution/spec/auth/scope/#resource-actions",
        ],
        when: PULLED_PACKAGES,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/token"),
            call(Method::Get, "/v2/*/tags/list"),
            call(Method::Get, "/v2/*/manifests/{}"),
            call(Method::Get, "/v2/*/blobs/{}"),
        ],
    },
    Permit {
        feature: "pull each image `packages` names on ghcr.io with the source's token",
        platform_permission: &[
            "a job's `GITHUB_TOKEN` with `packages: read`, run in a repository the package grants read access",
            "a classic token's `read:packages`",
        ],
        why: "GitHub's container registry lets a job's `GITHUB_TOKEN` pull a private package whose settings grant the job's repository read access, and a personal access token (classic) with `read:packages` otherwise. herald sends the source's token as HTTP Basic, with the username `herald`, to ghcr.io's token service at `https://ghcr.io/token` alone, and the bearer token it answers to ghcr.io alone; it sends no token to any other registry's host, nor on a blob's redirect",
        documented: &[
            "https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry",
            "https://docs.github.com/en/packages/managing-github-packages-using-github-actions-workflows/publishing-and-installing-a-package-with-github-actions",
            "https://docs.github.com/en/actions/concepts/security/github_token",
        ],
        when: GHCR_PULLED_PACKAGES,
        job: Job::Token(GHCR_JOB),
        calls: &[call(Method::Get, "/token")],
    },
    Permit {
        feature: "read its workflow runs",
        platform_permission: ACTIONS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/actions/workflow-runs#list-workflow-runs-for-a-repository--fine-grained-access-tokens",
        ],
        when: RUNS,
        job: Job::Token(ACTIONS_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/actions/runs")],
    },
    Permit {
        feature: "read the check suites on its default branch's head",
        platform_permission: CHECKS_READ,
        why: "GitHub's check-suite box lists GitHub App tokens alone, so a fine-grained token cannot read them",
        documented: &[
            "https://docs.github.com/en/rest/checks/suites#list-check-suites-for-a-git-reference--fine-grained-access-tokens",
        ],
        when: CHECKS,
        job: Job::Token(CHECKS_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/commits/{}/check-suites")],
    },
    Permit {
        feature: "read the commit statuses on its default branch's head",
        platform_permission: STATUSES_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/commits/statuses#list-commit-statuses-for-a-reference--fine-grained-access-tokens",
        ],
        when: CHECKS,
        job: Job::Token(STATUSES_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/commits/{}/statuses")],
    },
    Permit {
        feature: "read its code scanning alerts",
        platform_permission: &[
            "Code scanning alerts: read",
            "a classic token's `security_events`",
            "a classic token's `public_repo`, for a public repository",
        ],
        why: "GitHub's box documents no read without authentication",
        documented: &[
            "https://docs.github.com/en/rest/code-scanning/code-scanning#list-code-scanning-alerts-for-a-repository--fine-grained-access-tokens",
        ],
        when: When::Any(&[CODE_SCANNING, ADVISORIES]),
        job: Job::Token(Grant::Entries(&[Entry::read(
            JobPermission::SecurityEvents,
        )])),
        calls: &[call(Method::Get, "/repos/{}/{}/code-scanning/alerts")],
    },
    Permit {
        feature: "read its Dependabot alerts",
        platform_permission: &[
            "Dependabot alerts: read",
            "a classic token's `security_events`",
            "a classic token's `public_repo`, for a public repository",
        ],
        why: "GitHub's box documents no read without authentication",
        documented: &[
            "https://docs.github.com/en/rest/dependabot/alerts#list-dependabot-alerts-for-a-repository--fine-grained-access-tokens",
        ],
        when: When::Any(&[DEPENDABOT, ADVISORIES]),
        job: Job::Token(Grant::Entries(&[Entry::read(
            JobPermission::VulnerabilityAlerts,
        )])),
        calls: &[call(Method::Get, "/repos/{}/{}/dependabot/alerts")],
    },
    Permit {
        feature: "read its secret scanning alerts",
        platform_permission: &[
            "Secret scanning alerts: read, of an administrator of the repository or its organization",
            "a classic token's `repo` or `security_events`",
            "a classic token's `public_repo`, for a public repository",
        ],
        why: "GitHub's box documents no read without authentication and names the administrator",
        documented: &[
            "https://docs.github.com/en/rest/secret-scanning/secret-scanning#list-secret-scanning-alerts-for-a-repository--fine-grained-access-tokens",
        ],
        when: When::Any(&[SECRET_SCANNING, ADVISORIES]),
        job: Job::Token(Grant::Cannot(SECRET_SCANNING_JOB)),
        calls: &[call(Method::Get, "/repos/{}/{}/secret-scanning/alerts")],
    },
    Permit {
        feature: "read an organization's code scanning, Dependabot and secret scanning alerts at once for a view's advisories overview, and each further page GitHub's `Link` header names",
        platform_permission: &[
            "Code scanning alerts, Dependabot alerts and Secret scanning alerts: read, of an organization owner or security manager",
            "a classic token's `security_events`",
        ],
        why: "GitHub's organization alert boxes name the organization owner or security manager; GitHub's pagination guide names no credential for the pages its `Link` header names",
        documented: &[
            "https://docs.github.com/en/rest/code-scanning/code-scanning#list-code-scanning-alerts-for-an-organization--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/dependabot/alerts#list-dependabot-alerts-for-an-organization--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/secret-scanning/secret-scanning#list-secret-scanning-alerts-for-an-organization--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/using-the-rest-api/using-pagination-in-the-rest-api#using-link-headers",
        ],
        when: When::All(&[
            ADVISORIES,
            OWNER,
            When::Any(&[
                When::Unset("view.advisories_from"),
                When::Is("view.advisories_from", "owner"),
            ]),
            When::Depends("the owner being an organization"),
        ]),
        job: Job::Token(BEYOND_JOB),
        calls: &[
            call(Method::Get, "/orgs/{}/code-scanning/alerts"),
            call(Method::Get, "/orgs/{}/dependabot/alerts"),
            call(Method::Get, "/orgs/{}/secret-scanning/alerts"),
        ],
    },
    Permit {
        feature: "list its pull requests",
        platform_permission: PULLS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/pulls/pulls#list-pull-requests--fine-grained-access-tokens",
        ],
        when: When::Any(&[PULLS, VIEW, MERGE_QUEUE]),
        job: Job::Token(PULLS_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/pulls")],
    },
    Permit {
        feature: "list its issues, and a view release's milestone issues",
        platform_permission: &["Issues: read"],
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/issues/issues#list-repository-issues--fine-grained-access-tokens",
        ],
        when: When::Any(&[ISSUES, ISSUE_ROWS]),
        job: Job::Token(Grant::Entries(&[Entry::read(JobPermission::Issues)])),
        calls: &[call(Method::Get, "/repos/{}/{}/issues")],
    },
    Permit {
        feature: "read its milestones, and a view release's milestone header",
        platform_permission: ISSUES_OR_PULLS,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/issues/milestones#list-milestones--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/issues/milestones#get-a-milestone--fine-grained-access-tokens",
        ],
        when: When::Any(&[MILESTONES, HEADER, ISSUE_ROWS]),
        job: Job::Token(ISSUES_OR_PULLS_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/milestones"),
            call(Method::Get, "/repos/{}/{}/milestones/{}"),
        ],
    },
    Permit {
        feature: "receive its deployment and deployment_status events through a GitHub App",
        platform_permission: &["Deployments: read"],
        why: "GitHub's deployment and deployment_status events reach a GitHub App only with at least read access to Deployments; a repository's own webhook needs no permission of herald",
        documented: &[
            "https://docs.github.com/en/webhooks/webhook-events-and-payloads#deployment",
            "https://docs.github.com/en/webhooks/webhook-events-and-payloads#deployment_status",
        ],
        when: DEPLOYMENTS,
        job: Job::Apart,
        calls: &[],
    },
    Permit {
        feature: "list the owner's repositories",
        platform_permission: METADATA_READ,
        why: "GitHub's boxes name Metadata: read for private repositories; a user's public repositories need none",
        documented: &[
            "https://docs.github.com/en/rest/repos/repos#list-organization-repositories--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/repos/repos#list-repositories-for-a-user--fine-grained-access-tokens",
        ],
        when: OWNER,
        job: Job::Token(BEYOND_JOB),
        calls: &[
            call(Method::Get, "/orgs/{}/repos"),
            call(Method::Get, "/users/{}/repos"),
        ],
    },
    Permit {
        feature: "read the owner's events, which name the members to poll",
        platform_permission: &[],
        why: "GitHub's event boxes name no permission; a user's private events need Events: read",
        documented: &[
            "https://docs.github.com/en/rest/activity/events#list-public-organization-events--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/activity/events#list-events-for-the-authenticated-user--fine-grained-access-tokens",
        ],
        when: When::All(&[OWNER, When::Is("transport", "events")]),
        job: Job::Token(BEYOND_JOB),
        calls: &[
            call(Method::Get, "/orgs/{}/events"),
            call(Method::Get, "/users/{}/events"),
        ],
    },
    Permit {
        feature: "ask GitHub's GraphQL API for the members' releases and tags, a view's open pull requests, an owner view's pull requests, and a merge queue's entries",
        platform_permission: &[UNDOCUMENTED],
        why: "GitHub's GraphQL guide says only that the data a query asks for decides the permissions it needs, and names `public_repo` for public repositories",
        documented: &[GRAPHQL_DOCS],
        when: When::Any(&[
            When::All(&[
                OWNER,
                When::Any(&[
                    When::Is("transport", "graphql"),
                    When::All(&[
                        When::Any(&[
                            When::Unset("transport"),
                            When::Is("transport", "auto"),
                            When::Is("transport", "events"),
                        ]),
                        When::Any(&[When::Set("token"), When::Set("app")]),
                    ]),
                ]),
            ]),
            When::All(&[VIEW, When::Any(&[When::Set("token"), When::Set("app")])]),
            MERGE_QUEUE,
        ]),
        job: Job::Token(Grant::Unnamed(GRAPHQL_JOB)),
        calls: &[call(Method::Post, "/graphql")],
    },
    Permit {
        feature: "read a member file naming the owner's members, and a CODEOWNERS file",
        platform_permission: CONTENTS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/repos/contents#get-repository-content--fine-grained-access-tokens",
        ],
        when: When::Any(&[When::Set("members"), CODEOWNERS]),
        job: Job::Token(CONTENTS_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/contents/*")],
    },
    Permit {
        feature: "read a view's pull requests' reviews",
        platform_permission: PULLS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/pulls/reviews#list-reviews-for-a-pull-request--fine-grained-access-tokens",
        ],
        when: When::Any(&[VIEW, MERGE_QUEUE]),
        job: Job::Token(PULLS_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/pulls/{}/reviews")],
    },
    Permit {
        feature: "read the check runs on a pull request's head, on a view release's base branch and on a merge queue's heads",
        platform_permission: CHECKS_READ,
        why: "GitHub's check-run box lists GitHub App tokens alone, so a fine-grained token cannot read them",
        documented: &[
            "https://docs.github.com/en/rest/checks/runs#list-check-runs-for-a-git-reference--fine-grained-access-tokens",
        ],
        when: When::Any(&[VIEW, BASE, MERGE_QUEUE]),
        job: Job::Token(CHECKS_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/commits/{}/check-runs")],
    },
    Permit {
        feature: "read the combined commit status on a pull request's head, on a view release's base branch and on a merge queue's heads",
        platform_permission: STATUSES_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/commits/statuses#get-the-combined-status-for-a-specific-reference--fine-grained-access-tokens",
        ],
        when: When::Any(&[VIEW, BASE, MERGE_QUEUE]),
        job: Job::Token(STATUSES_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/commits/{}/status")],
    },
    Permit {
        feature: "read the files a view's pull requests change, for conflicts and areas",
        platform_permission: PULLS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/pulls/pulls#list-pull-requests-files--fine-grained-access-tokens",
        ],
        when: FILES,
        job: Job::Token(PULLS_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/pulls/{}/files")],
    },
    Permit {
        feature: "read one pull request, for an owner view, a merge queue, a re-run and an approval",
        platform_permission: &["Pull requests: read", "Contents: read"],
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/pulls/pulls#get-a-pull-request--fine-grained-access-tokens",
        ],
        when: When::Any(&[OWNER_VIEW, MERGE_QUEUE, SIGN_IN, APPROVE_SIGN_IN]),
        job: Job::Token(Grant::Any(&[
            Entry::read(JobPermission::PullRequests),
            Entry::read(JobPermission::Contents),
        ])),
        calls: &[call(Method::Get, "/repos/{}/{}/pulls/{}")],
    },
    Permit {
        feature: "search the owner's open pull requests for an owner view",
        platform_permission: &[],
        why: "GitHub's search box names no permission",
        documented: &[
            "https://docs.github.com/en/rest/search/search#search-issues-and-pull-requests--fine-grained-access-tokens",
        ],
        when: OWNER_VIEW,
        job: Job::Token(BEYOND_JOB),
        calls: &[call(Method::Get, "/search/issues")],
    },
    Permit {
        feature: "read the workflow runs a view's capacity overview counts",
        platform_permission: ACTIONS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/actions/workflow-runs#list-workflow-runs-for-a-repository--fine-grained-access-tokens",
        ],
        when: CAPACITY,
        job: Job::Token(ACTIONS_JOB),
        calls: &[call(Method::Get, "/repos/{}/{}/actions/runs")],
    },
    Permit {
        feature: "read the failed runs and their jobs a rule plans re-runs of",
        platform_permission: ACTIONS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/actions/workflow-runs#list-workflow-runs-for-a-repository--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/actions/workflow-jobs#list-jobs-for-a-workflow-run--fine-grained-access-tokens",
        ],
        when: FLAKY,
        job: Job::Token(ACTIONS_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/actions/runs"),
            call(Method::Get, "/repos/{}/{}/actions/runs/{}/jobs"),
        ],
    },
    Permit {
        feature: "read the organization's teams and their members, for `teams = \"forge\"`",
        platform_permission: &[
            "Members: read, on the organization",
            "a classic token's `read:org`",
        ],
        why: "GitHub's team pages say these need an authenticated member of the organization",
        documented: &[
            "https://docs.github.com/en/rest/teams/teams#list-teams--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/teams/members#list-team-members--fine-grained-access-tokens",
        ],
        when: TEAMS,
        job: Job::Token(BEYOND_JOB),
        calls: &[
            call(Method::Get, "/orgs/{}/teams"),
            call(Method::Get, "/orgs/{}/teams/{}/members"),
        ],
    },
    Permit {
        feature: "read the repository's merge settings, branches, rules and the role of each person a merge queue meets",
        platform_permission: METADATA_READ,
        why: "GitHub's boxes name Metadata: read; its repository page says merge-related settings need Contents: read and write",
        documented: &[
            "https://docs.github.com/en/rest/repos/repos#get-a-repository",
            "https://docs.github.com/en/rest/repos/rules#get-rules-for-a-branch--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/collaborators/collaborators#get-repository-permissions-for-a-user--fine-grained-access-tokens",
        ],
        when: MERGE_QUEUE,
        job: Job::Token(METADATA_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/rules/branches/{}"),
            call(Method::Get, "/repos/{}/{}/collaborators/{}/permission"),
        ],
    },
    Permit {
        feature: "read the branches, commits, comparisons and fork activity a merge queue proves pull requests on",
        platform_permission: CONTENTS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/branches/branches#get-a-branch--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/commits/commits#get-a-commit--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/commits/commits#compare-two-commits--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/repos/repos#list-repository-activities--fine-grained-access-tokens",
        ],
        when: MERGE_QUEUE,
        job: Job::Token(CONTENTS_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/branches/{}"),
            call(Method::Get, "/repos/{}/{}/commits/{}"),
            call(Method::Get, "/repos/{}/{}/compare/{}"),
            call(Method::Get, "/repos/{}/{}/activity"),
        ],
    },
    Permit {
        feature: "read the events and comments a merge queue reads gestures from",
        platform_permission: ISSUES_OR_PULLS,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/issues/events#list-issue-events--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/issues/comments#list-issue-comments--fine-grained-access-tokens",
        ],
        when: MERGE_QUEUE,
        job: Job::Token(ISSUES_OR_PULLS_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/issues/{}/events"),
            call(Method::Get, "/repos/{}/{}/issues/{}/comments"),
        ],
    },
    Permit {
        feature: "read the repository's default workflow permissions, for who else may write it",
        platform_permission: &["Administration: read"],
        why: "GitHub's endpoint box names Administration: read; a classic token needs `repo`; without it doctor names the default unread",
        documented: &[
            "https://docs.github.com/en/rest/actions/permissions#get-default-workflow-permissions-for-a-repository",
            "https://docs.github.com/en/rest/authentication/permissions-required-for-fine-grained-personal-access-tokens",
        ],
        when: WRITERS,
        job: Job::Token(ADMINISTRATION_JOB),
        calls: &[call(
            Method::Get,
            "/repos/{}/{}/actions/permissions/workflow",
        )],
    },
    Permit {
        feature: "read the repository's workflow files, for who else may write it",
        platform_permission: CONTENTS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/git/trees#get-a-tree--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/repos/contents#get-repository-content--fine-grained-access-tokens",
        ],
        when: WRITERS,
        job: Job::Token(CONTENTS_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/git/trees/*"),
            call(Method::Get, "/repos/{}/{}/contents/*"),
        ],
    },
    Permit {
        feature: "list the Apps installed on the repository's organization, for who else may write it",
        platform_permission: &["Administration: read, on the organization"],
        why: "GitHub's endpoint page lists them to an organization's owners alone, and its permission tables name organization Administration: read; without it doctor names the Apps unread",
        documented: &[
            "https://docs.github.com/en/rest/orgs/orgs#list-app-installations-for-an-organization",
            "https://docs.github.com/en/rest/authentication/permissions-required-for-github-apps",
        ],
        when: When::All(&[WRITERS, When::Depends("the owner being an organization")]),
        job: Job::Token(BEYOND_JOB),
        calls: &[call(Method::Get, "/orgs/{}/installations")],
    },
    Permit {
        feature: "hand a pull request to GitHub's merge queue with the merge queue's write credential",
        platform_permission: &[UNDOCUMENTED],
        why: "GitHub's GraphQL reference names no permission for `enqueuePullRequest`; a \"Merge queues\" repository permission exists, which GitHub's installation-token page says manages a repository's merge queues, but no page ties it to this mutation, so it may be needed; herald narrows a minted App token to Contents: write and Pull requests: write",
        documented: &[
            "https://docs.github.com/en/graphql/reference/pulls#mutation-enqueuepullrequest",
            "https://docs.github.com/en/rest/apps/apps#create-an-installation-access-token-for-an-app",
            GRAPHQL_DOCS,
        ],
        when: FORGE_RUNS,
        job: Job::Write(Grant::Unnamed(GRAPHQL_JOB)),
        calls: &[call(Method::Post, "/graphql")],
    },
    Permit {
        feature: "take a pull request out of GitHub's merge queue with the merge queue's write credential",
        platform_permission: &[UNDOCUMENTED],
        why: "GitHub's GraphQL reference names no permission for `dequeuePullRequest`; the \"Merge queues\" repository permission may be needed, as for the hand-off",
        documented: &[
            "https://docs.github.com/en/graphql/reference/pulls#mutation-dequeuepullrequest",
            "https://docs.github.com/en/rest/apps/apps#create-an-installation-access-token-for-an-app",
            GRAPHQL_DOCS,
        ],
        when: FORGE_RUNS,
        job: Job::Write(Grant::Unnamed(GRAPHQL_JOB)),
        calls: &[call(Method::Post, "/graphql")],
    },
    Permit {
        feature: "update a pull request's branch from its base, for herald's own queue",
        platform_permission: &[UPDATE_PERMISSIONS.titled],
        why: "GitHub's box names Pull requests: write, and its description adds write on the head repository's contents for an App",
        documented: &[
            "https://docs.github.com/en/rest/pulls/pulls#update-a-pull-request-branch--fine-grained-access-tokens",
        ],
        when: HERALD_RUNS,
        job: Job::Write(Grant::Entries(&[
            Entry::write(JobPermission::PullRequests),
            Entry::write(JobPermission::Contents),
        ])),
        calls: &[call(Method::Put, "/repos/{}/{}/pulls/{}/update-branch")],
    },
    Permit {
        feature: "merge a pull request, for herald's own queue",
        platform_permission: &[MERGE_PERMISSIONS.titled],
        why: "GitHub's box names Contents: write; GitHub says the call merges no pull request into a branch only its merge queue merges into, where herald's queue takes no step",
        documented: &[
            "https://docs.github.com/en/rest/pulls/pulls#merge-a-pull-request--fine-grained-access-tokens",
        ],
        when: HERALD_RUNS,
        job: Job::Write(Grant::Entries(&[Entry::write(JobPermission::Contents)])),
        calls: &[call(Method::Put, "/repos/{}/{}/pulls/{}/merge")],
    },
    Permit {
        feature: "re-run a failed job, for a merge queue's retries and `herald rerun --apply`",
        platform_permission: &[RERUN_PERMISSIONS.titled, "a classic token's `repo`"],
        why: "GitHub's box names Actions: write",
        documented: &[
            "https://docs.github.com/en/rest/actions/workflow-runs#re-run-a-job-from-a-workflow-run--fine-grained-access-tokens",
        ],
        when: When::Any(&[RETRIES, When::All(&[SIGN_IN, When::Set("write")])]),
        job: Job::Write(Grant::Entries(&[Entry::write(JobPermission::Actions)])),
        calls: &[call(Method::Post, "/repos/{}/{}/actions/jobs/{}/rerun")],
    },
    Permit {
        feature: "find a GitHub App's installation and mint its token for the source's reads",
        platform_permission: JWT,
        why: "GitHub's App pages name no permission and require a JWT; with no `permissions` body the token carries every permission the installation has",
        documented: &[
            "https://docs.github.com/en/rest/apps/apps#get-a-repository-installation-for-the-authenticated-app--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/apps/apps#create-an-installation-access-token-for-an-app--fine-grained-access-tokens",
        ],
        when: When::Any(&[APP, WRITE_APP]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/orgs/{}/installation"),
            call(Method::Get, "/users/{}/installation"),
            call(Method::Get, "/repos/{}/{}/installation"),
            call(Method::Get, "/app/installations/{}"),
            call(Method::Post, "/app/installations/{}/access_tokens"),
        ],
    },
    Permit {
        feature: "revoke a minted App token that holds more than herald asked for",
        platform_permission: &[],
        why: "GitHub's box names no permission; the token revokes itself",
        documented: &[
            "https://docs.github.com/en/rest/apps/installations#revoke-an-installation-access-token--fine-grained-access-tokens",
        ],
        when: WRITE_APP,
        job: Job::Apart,
        calls: &[call(Method::Delete, "/installation/token")],
    },
    Permit {
        feature: "sign an operator or a person in by GitHub's device flow, for `herald rerun --apply` and an approval",
        platform_permission: &["device flow enabled in the App's or OAuth app's settings"],
        why: "GitHub's device flow sends no token; a GitHub App's user token holds what both the App and the user may do, and an OAuth app's the scopes it asks",
        documented: &[
            "https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app#using-the-device-flow-to-generate-a-user-access-token",
            "https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#device-flow",
        ],
        when: When::Any(&[SIGN_IN, APPROVE_SIGN_IN]),
        job: Job::Apart,
        calls: &[
            call(Method::Post, "/login/device/code"),
            call(Method::Post, "/login/oauth/access_token"),
        ],
    },
    Permit {
        feature: "read who signed in and, for a GitHub App's user token, the App and its installations",
        platform_permission: &[],
        why: "GitHub's boxes name no permission; a classic token's `read:user` or `user` is needed only for the private user response",
        documented: &[
            "https://docs.github.com/en/rest/users/users#get-the-authenticated-user--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/apps/installations#list-app-installations-accessible-to-the-user-access-token--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/apps/apps#get-an-app--fine-grained-access-tokens",
            CLASSIC,
        ],
        when: When::Any(&[SIGN_IN, APPROVE_SIGN_IN]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/user"),
            call(Method::Get, "/user/installations"),
            call(Method::Get, "/apps/{}"),
        ],
    },
    Permit {
        feature: "read the job and run `herald rerun --apply` re-runs",
        platform_permission: ACTIONS_READ,
        why: PUBLIC_WHY,
        documented: &[
            "https://docs.github.com/en/rest/actions/workflow-jobs#get-a-job-for-a-workflow-run--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/actions/workflow-runs#get-a-workflow-run--fine-grained-access-tokens",
        ],
        when: SIGN_IN,
        job: Job::Token(ACTIONS_JOB),
        calls: &[
            call(Method::Get, "/repos/{}/{}/actions/jobs/{}"),
            call(Method::Get, "/repos/{}/{}/actions/runs/{}"),
        ],
    },
    Permit {
        feature: "sign a viewer in to the status page by GitHub's device flow or web redirect, and read with their own token whether they administer each repository the record names",
        platform_permission: &[
            "the device flow enabled, or the callback URL set, in the App's or OAuth app's settings",
        ],
        why: "GitHub's sign-in sends no token and names no permission; a GitHub App's user token reads a private repository's `permissions` with the App's Metadata: read, and an OAuth app's token only a public one",
        documented: &[
            "https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps",
            "https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app",
            "https://docs.github.com/en/rest/repos/repos#get-a-repository--fine-grained-access-tokens",
        ],
        when: STATUS_SIGN_IN,
        job: Job::Apart,
        calls: &[
            call(Method::Post, "/login/device/code"),
            call(Method::Post, "/login/oauth/access_token"),
            call(Method::Get, "/repos/{}/{}"),
        ],
    },
    Permit {
        feature: "approve a pull request as the person who pressed Review",
        platform_permission: &["Pull requests: write"],
        why: "GitHub's review box names Pull requests: write and does not tell the approving event apart",
        documented: &[
            "https://docs.github.com/en/rest/pulls/reviews#create-a-review-for-a-pull-request--fine-grained-access-tokens",
        ],
        when: APPROVE_SIGN_IN,
        job: Job::Apart,
        calls: &[call(Method::Post, "/repos/{}/{}/pulls/{}/reviews")],
    },
];

/// Where a GitHub source calls.
pub(crate) const HOSTS: &[Host] = &[
    Host {
        origin: "{api=https://api.github.com}",
        when: When::Always,
    },
    Host {
        origin: "https://{registry}, ghcr.io beside api.github.com and containers.<host> beside any other api where unset, and https://pkg-containers.githubusercontent.com, where ghcr.io redirects a config blob",
        when: PULLED_PACKAGES,
    },
    Host {
        origin: "{sign_in.web=https://github.com}",
        when: SIGN_IN,
    },
    Host {
        origin: "{approve_sign_in.web=https://github.com}",
        when: APPROVE_SIGN_IN,
    },
    Host {
        origin: "the web root `[status] sign_in.web` names, else the API's",
        when: STATUS_SIGN_IN,
    },
];

/// What a GitHub source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "the token as `Authorization: Bearer`, GitHub's `Accept` and API version headers, and herald's `User-Agent`",
    "the token as HTTP Basic, with the username `herald`, to ghcr.io's token service alone, and the bearer token it answers to ghcr.io alone, where the source reads its images through the registry; nothing of it to any other registry, which it asks with no credential, and nothing of herald's on a blob's redirect",
    "the repository's or owner's name, and a pull request's, tag's, run's or job's number or name, in the path",
    "a GraphQL query and its variables, naming the repository, a pull request's node id and its head",
    "the validators GitHub last answered, so an unchanged answer costs nothing",
    "a device flow's client id and device code, and a narrowed token's repository and permissions",
    "a status page sign-in's client id and device code, or its client secret, code and PKCE verifier, sent to the web root alone",
];
