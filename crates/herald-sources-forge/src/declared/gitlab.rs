//! What a GitLab source may do (ADR-0100).

use herald_kinds::{Host, Job, Permit, UNDOCUMENTED, When};
use lunarlight_http::Method;

use super::{
    ADVISORIES, ALERTS, APPROVE_SIGN_IN, BASE, CAPACITY, CODEOWNERS, FILES, FLAKY, FORGE_RUNS,
    HEADER, HERALD_RUNS, ISSUE_ROWS, ISSUES, MERGE_QUEUE, MILESTONES, OWNER, OWNER_VIEW, PACKAGES,
    PULLS, RELEASES, RETRIES, RUNS, SIGN_IN, TAGS, TEAMS, VIEW, call,
};

const SCOPES: &str = "https://docs.gitlab.com/security/tokens/access_token_scopes/";
const READ: &[&str] = &["`read_api` or `api`"];
const READ_WHY: &str = "GitLab's scope page gives `read_api` and `api` read access to the API, and the endpoint's page names no role; a public project's reads need none";
const BATCHED: When = When::Any(&[
    When::Is("transport", "graphql"),
    When::All(&[
        When::Any(&[
            When::Unset("transport"),
            When::Is("transport", "auto"),
            When::Is("transport", "events"),
        ]),
        When::Set("token"),
    ]),
]);
const MEMBER_HOOKS: When = When::Any(&[
    When::Is("member_hooks", "setup"),
    When::Is("member_hooks", "round"),
]);
const COUNTS: When = When::Any(&[
    When::All(&[
        MILESTONES,
        When::Any(&[
            When::Unset("milestones.counts"),
            When::Is("milestones.counts", "true"),
        ]),
    ]),
    HEADER,
]);
const GROUP_MILESTONES: When = When::Any(&[
    When::All(&[MILESTONES, When::Is("milestones.group", "true")]),
    HEADER,
]);
const AS_TOKEN: When = When::All(&[When::Is("approve", "as-person"), When::Set("approve_token")]);
const AS_HERALD: When = When::All(&[
    When::Set("approve_bot"),
    When::Any(&[When::Unset("approve"), When::Is("approve", "as-herald")]),
]);
const APPROVING: When = When::Any(&[APPROVE_SIGN_IN, AS_TOKEN, AS_HERALD]);
const SIGNED_IN: When = When::Any(&[SIGN_IN, APPROVE_SIGN_IN]);

/// When the status page signs a viewer in through the source.
const STATUS_SIGN_IN: When =
    When::Depends("the source being the one `[status] sign_in.source` names");

/// What a GitLab source may do.
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "read the project, each member's, and the role a re-run's operator or a merge queue's people hold",
        platform_permission: READ,
        why: READ_WHY,
        documented: &[
            "https://docs.gitlab.com/api/projects/#retrieve-a-project",
            SCOPES,
        ],
        when: When::Always,
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v4/projects/{}")],
    },
    Permit {
        feature: "read its releases, by tag for `herald release`",
        platform_permission: &["`read_api` or `api`, with the Planner role or above"],
        why: "GitLab's permissions page lists viewing releases for the Planner role and above, the Guest role only for their assets",
        documented: &[
            "https://docs.gitlab.com/api/releases/#authentication",
            "https://docs.gitlab.com/user/permissions/#projects",
            SCOPES,
        ],
        when: RELEASES,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/releases"),
            call(Method::Get, "/api/v4/projects/{}/releases/*"),
        ],
    },
    Permit {
        feature: "list its tags",
        platform_permission: READ,
        why: READ_WHY,
        documented: &[
            "https://docs.gitlab.com/api/tags/#list-all-project-repository-tags",
            SCOPES,
        ],
        when: TAGS,
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v4/projects/{}/repository/tags")],
    },
    Permit {
        feature: "list its packages, its container repositories and their tags",
        platform_permission: &[
            "`read_api` or `api`; the Reporter role or above for a private container registry",
        ],
        why: "GitLab's permissions page lets the Guest role pull packages, and its container registry page gives the Reporter role and above every registry's images, the Guest role and anyone else only by the registry's visibility",
        documented: &[
            "https://docs.gitlab.com/api/packages/#for-a-project",
            "https://docs.gitlab.com/user/permissions/#project-packages-and-registries",
            "https://docs.gitlab.com/user/packages/container_registry/#container-registry-visibility-permissions",
            SCOPES,
        ],
        when: PACKAGES,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/packages"),
            call(Method::Get, "/api/v4/projects/{}/registry/repositories"),
            call(
                Method::Get,
                "/api/v4/projects/{}/registry/repositories/{}/tags",
            ),
            call(
                Method::Get,
                "/api/v4/projects/{}/registry/repositories/{}/tags/{}",
            ),
        ],
    },
    Permit {
        feature: "read its pipelines, for its runs, a view's capacity overview, a rule's re-run plans and a view release's base branch",
        platform_permission: &["`read_api` or `api`, with the Reporter role or above"],
        why: "GitLab's permissions page lets every role view pipelines and jobs, the Guest and Planner roles only where project-based pipeline visibility is on, and anyone on a public project with it on",
        documented: &[
            "https://docs.gitlab.com/user/permissions/#project-cicd",
            SCOPES,
        ],
        when: When::Any(&[RUNS, CAPACITY, FLAKY, BASE]),
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v4/projects/{}/pipelines")],
    },
    Permit {
        feature: "read a pipeline's jobs and one job, for a rule's re-run plans, a view release's base branch and `herald rerun --apply`",
        platform_permission: &["`read_api` or `api`, with the Reporter role or above"],
        why: "GitLab's permissions page lets every role view pipelines and jobs, the Guest and Planner roles only where project-based pipeline visibility is on",
        documented: &[
            "https://docs.gitlab.com/user/permissions/#project-cicd",
            SCOPES,
        ],
        when: When::Any(&[FLAKY, BASE, SIGN_IN]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/pipelines/{}/jobs"),
            call(Method::Get, "/api/v4/projects/{}/jobs/{}"),
        ],
    },
    Permit {
        feature: "read its vulnerabilities, for its alerts and a view's advisories overview",
        platform_permission: &[
            "`read_api` or `api`, with the Security Manager, Developer, Maintainer or Owner role, on GitLab Ultimate",
        ],
        why: "GitLab's vulnerability report and permissions page name those roles and the Ultimate tier",
        documented: &[
            "https://docs.gitlab.com/user/application_security/vulnerability_report/#view-the-vulnerability-report",
            "https://docs.gitlab.com/user/permissions/#project-application-security",
            "https://docs.gitlab.com/api/graphql/#token-authentication",
        ],
        when: When::Any(&[ALERTS, ADVISORIES]),
        job: Job::Apart,
        calls: &[call(Method::Post, "/api/graphql")],
    },
    Permit {
        feature: "ask GitLab's GraphQL API for the members' releases and tags",
        platform_permission: READ,
        why: "GitLab's GraphQL page gives `read_api` and `api` its queries; a CI job token cannot ask it",
        documented: &["https://docs.gitlab.com/api/graphql/#token-authentication"],
        when: When::All(&[OWNER, BATCHED]),
        job: Job::Apart,
        calls: &[call(Method::Post, "/api/graphql")],
    },
    Permit {
        feature: "list its merge requests, and read one",
        platform_permission: &["`read_api` or `api`, with the Guest role or above"],
        why: "GitLab's permissions page lets the Guest role and above view a merge request",
        documented: &[
            "https://docs.gitlab.com/user/permissions/#project-merge-requests",
            SCOPES,
        ],
        when: When::Any(&[PULLS, VIEW, MERGE_QUEUE, SIGN_IN, APPROVING]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/merge_requests"),
            call(Method::Get, "/api/v4/projects/{}/merge_requests/{}"),
        ],
    },
    Permit {
        feature: "list its issues, and a view release's milestone issues, a group milestone's from the group",
        platform_permission: &[
            "`read_api` or `api`, with the Guest role or above; the Planner role or above for confidential issues",
        ],
        why: "GitLab's permissions page lets every role view issues, and the Planner role and above confidential ones",
        documented: &[
            "https://docs.gitlab.com/user/permissions/#project-planning",
            "https://docs.gitlab.com/api/issues/#list-all-project-issues",
            SCOPES,
        ],
        when: When::Any(&[ISSUES, ISSUE_ROWS]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/issues"),
            call(Method::Get, "/api/v4/groups/{}/issues"),
        ],
    },
    Permit {
        feature: "read its milestones, and a view release's milestone header",
        platform_permission: READ,
        why: "GitLab's milestone pages name no role for reading them",
        documented: &[
            "https://docs.gitlab.com/api/milestones/#list-all-project-milestones",
            SCOPES,
        ],
        when: When::Any(&[MILESTONES, HEADER, ISSUE_ROWS]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/milestones"),
            call(Method::Get, "/api/v4/projects/{}/milestones/{}"),
        ],
    },
    Permit {
        feature: "read its group's milestones",
        platform_permission: READ,
        why: "GitLab's group milestone pages name no role for reading them",
        documented: &[
            "https://docs.gitlab.com/api/group_milestones/#list-group-milestones",
            SCOPES,
        ],
        when: GROUP_MILESTONES,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/groups/{}/milestones"),
            call(Method::Get, "/api/v4/groups/{}/milestones/{}"),
        ],
    },
    Permit {
        feature: "count each milestone's open and closed issues",
        platform_permission: READ,
        why: "GitLab's issue statistics page names no role; a project a token is no member of answers 404 where it is private",
        documented: &[
            "https://docs.gitlab.com/api/issues_statistics/#retrieve-issues-statistics-for-a-project",
            SCOPES,
        ],
        when: COUNTS,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/issues_statistics"),
            call(Method::Get, "/api/v4/groups/{}/issues_statistics"),
        ],
    },
    Permit {
        feature: "list the owner's projects",
        platform_permission: &["`read_api` or `api`; `read_user` for a user's"],
        why: "GitLab's scope page names `read_user` for read-only endpoints under /users; without a token only public projects come back",
        documented: &[
            "https://docs.gitlab.com/api/groups/#list-projects",
            "https://docs.gitlab.com/api/projects/#list-all-personal-projects-for-a-user",
            SCOPES,
        ],
        when: OWNER,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/groups/{}/projects"),
            call(Method::Get, "/api/v4/users/{}/projects"),
        ],
    },
    Permit {
        feature: "read a member file naming the owner's members, and a CODEOWNERS file",
        platform_permission: &[
            "`read_api`, `api` or `read_repository`, with the Guest role or above",
        ],
        why: "GitLab's repository files page names those scopes, and its permissions page lets the Guest role and above view a project's code",
        documented: &[
            "https://docs.gitlab.com/api/repository_files/#available-scopes-for-personal-access-tokens",
            "https://docs.gitlab.com/user/permissions/#project-repositories",
        ],
        when: When::Any(&[When::Set("members"), CODEOWNERS]),
        job: Job::Apart,
        calls: &[call(
            Method::Get,
            "/api/v4/projects/{}/repository/files/{}/raw",
        )],
    },
    Permit {
        feature: "find the users and groups a CODEOWNERS file, a merge queue and herald's bot name",
        platform_permission: &["`read_user`, `read_api` or `api`"],
        why: "GitLab's scope page gives `read_user` the read-only endpoints under /users",
        documented: &[
            "https://docs.gitlab.com/api/users/#list-all-users",
            "https://docs.gitlab.com/api/groups/#retrieve-a-group",
            SCOPES,
        ],
        when: When::Any(&[CODEOWNERS, MERGE_QUEUE, AS_HERALD]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/users"),
            call(Method::Get, "/api/v4/groups/{}"),
        ],
    },
    Permit {
        feature: "list and add a webhook on each member project",
        platform_permission: &["`api`, with the Maintainer or Owner role"],
        why: "GitLab's webhook page and permissions page name the Maintainer and Owner roles; `read_api` reads but does not add",
        documented: &[
            "https://docs.gitlab.com/api/project_webhooks/#add-a-webhook-to-a-project",
            "https://docs.gitlab.com/user/permissions/#projects",
            SCOPES,
        ],
        when: MEMBER_HOOKS,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/hooks"),
            call(Method::Post, "/api/v4/projects/{}/hooks"),
        ],
    },
    Permit {
        feature: "read the scopes and expiry of the token adding webhooks, or of a person's approve token",
        platform_permission: &[UNDOCUMENTED],
        why: "GitLab's personal access token page names no legacy scope for reading a token itself; a fine-grained token needs Personal Access Token: Read",
        documented: &[
            "https://docs.gitlab.com/api/personal_access_tokens/#self-inform",
            "https://docs.gitlab.com/auth/tokens/fine_grained_access_tokens_rest/#personal-access-token",
        ],
        when: When::Any(&[
            MEMBER_HOOKS,
            When::All(&[AS_TOKEN, When::Is("approve_token.expiry", "true")]),
        ]),
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v4/personal_access_tokens/self")],
    },
    Permit {
        feature: "list the owner's merge requests for an owner view",
        platform_permission: READ,
        why: "GitLab's group merge requests page names no role",
        documented: &[
            "https://docs.gitlab.com/api/merge_requests/#list-group-merge-requests",
            SCOPES,
        ],
        when: OWNER_VIEW,
        job: Job::Apart,
        calls: &[call(Method::Get, "/api/v4/groups/{}/merge_requests")],
    },
    Permit {
        feature: "read the diffs of a view's merge requests, for conflicts and areas",
        platform_permission: READ,
        why: "GitLab's merge request pages name no role for its sub-resources beyond viewing the merge request",
        documented: &[
            "https://docs.gitlab.com/api/merge_requests/#list-merge-request-diffs",
            SCOPES,
        ],
        when: FILES,
        job: Job::Apart,
        calls: &[call(
            Method::Get,
            "/api/v4/projects/{}/merge_requests/{}/diffs",
        )],
    },
    Permit {
        feature: "read its merge trains, for a view's queue column and a merge queue",
        platform_permission: &[
            "`read_api` or `api`, with the Developer, Maintainer or Owner role, on GitLab Premium or Ultimate",
        ],
        why: "GitLab's merge trains page names those roles and tiers",
        documented: &["https://docs.gitlab.com/api/merge_trains/", SCOPES],
        when: When::Any(&[When::Is("view.queue", "true"), MERGE_QUEUE]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/projects/{}/merge_trains"),
            call(Method::Get, "/api/v4/projects/{}/merge_trains/{}"),
            call(
                Method::Get,
                "/api/v4/projects/{}/merge_trains/merge_requests/{}",
            ),
        ],
    },
    Permit {
        feature: "read the group's subgroups and members, for `teams = \"forge\"`",
        platform_permission: READ,
        why: "GitLab's group pages name no role; without a token only public groups come back",
        documented: &[
            "https://docs.gitlab.com/api/groups/#list-descendant-groups",
            "https://docs.gitlab.com/api/group_members/#list-all-group-members",
            SCOPES,
        ],
        when: TEAMS,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/groups/{}/descendant_groups"),
            call(Method::Get, "/api/v4/groups/{}/members"),
        ],
    },
    Permit {
        feature: "read the label events, notes, versions, branches, commit statuses and members a merge queue proves merge requests with",
        platform_permission: &[
            "`read_api` or `api`; the Reporter role or above for commit statuses",
        ],
        why: "GitLab's permissions page lets the Reporter role and above view commit statuses; its pages name no role for the rest",
        documented: &[
            "https://docs.gitlab.com/api/merge_requests/#retrieve-merge-request-diff-versions",
            "https://docs.gitlab.com/api/notes/#list-all-merge-request-notes",
            "https://docs.gitlab.com/api/branches/#retrieve-a-repository-branch",
            "https://docs.gitlab.com/user/permissions/#project-repositories",
            "https://docs.gitlab.com/api/project_members/#retrieve-a-member-of-a-project",
            SCOPES,
        ],
        when: When::Any(&[MERGE_QUEUE, AS_HERALD]),
        job: Job::Apart,
        calls: &[
            call(
                Method::Get,
                "/api/v4/projects/{}/merge_requests/{}/resource_label_events",
            ),
            call(Method::Get, "/api/v4/projects/{}/merge_requests/{}/notes"),
            call(
                Method::Get,
                "/api/v4/projects/{}/merge_requests/{}/versions",
            ),
            call(Method::Get, "/api/v4/projects/{}/repository/branches/{}"),
            call(
                Method::Get,
                "/api/v4/projects/{}/repository/commits/{}/statuses",
            ),
            call(Method::Get, "/api/v4/projects/{}/members/all/{}"),
        ],
    },
    Permit {
        feature: "add a merge request to its merge train with the merge queue's write credential",
        platform_permission: &[
            "`api`, with the Developer, Maintainer or Owner role and merge or push permission on the target branch, on GitLab Premium or Ultimate",
        ],
        why: "GitLab's merge trains pages name those roles, the branch permission and the tiers",
        documented: &[
            "https://docs.gitlab.com/api/merge_trains/#add-a-merge-request-to-a-merge-train",
            "https://docs.gitlab.com/ci/pipelines/merge_trains/#add-a-merge-request-to-a-merge-train",
            SCOPES,
        ],
        when: FORGE_RUNS,
        job: Job::Apart,
        calls: &[call(
            Method::Post,
            "/api/v4/projects/{}/merge_trains/merge_requests/{}",
        )],
    },
    Permit {
        feature: "read GitLab's version, then cancel a merge request's auto-merge with the merge queue's write credential, taking it off the train: `cancel_auto_merge` from GitLab 19.5, `cancel_merge_when_pipeline_succeeds` before it, where the version cannot be read and where `cancel_auto_merge` answers 404 or 405",
        platform_permission: &[
            "`api`, of the merge request's author or the Developer, Maintainer or Owner role",
        ],
        why: "GitLab's auto-merge page names the author and those roles; its merge trains page says a merge request leaves a train by cancelling its auto-merge; its metadata page, serving `GET /version`, names no scope",
        documented: &[
            "https://docs.gitlab.com/api/merge_requests/#cancel-auto-merge",
            "https://docs.gitlab.com/api/merge_requests/#cancel-merge-when-pipeline-succeeds-deprecated",
            "https://docs.gitlab.com/user/project/merge_requests/auto_merge/#cancel-an-auto-merge",
            "https://docs.gitlab.com/api/merge_trains/#remove-a-merge-request-from-a-merge-train",
            "https://docs.gitlab.com/api/metadata/",
        ],
        when: FORGE_RUNS,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/version"),
            call(
                Method::Post,
                "/api/v4/projects/{}/merge_requests/{}/cancel_auto_merge",
            ),
            call(
                Method::Post,
                "/api/v4/projects/{}/merge_requests/{}/cancel_merge_when_pipeline_succeeds",
            ),
        ],
    },
    Permit {
        feature: "rebase a merge request on its target branch, for herald's own queue",
        platform_permission: &["`api`, with push permission on the source branch"],
        why: "GitLab's rebase page ties it to push permission on the source branch and names no role",
        documented: &[
            "https://docs.gitlab.com/api/merge_requests/#rebase-a-merge-request",
            SCOPES,
        ],
        when: HERALD_RUNS,
        job: Job::Apart,
        calls: &[call(
            Method::Put,
            "/api/v4/projects/{}/merge_requests/{}/rebase",
        )],
    },
    Permit {
        feature: "merge a merge request, for herald's own queue",
        platform_permission: &["`api`, of an account the protected branch allows to merge"],
        why: "GitLab's merge page answers 401 without merge permission, and a protected branch's \"Allowed to merge\" decides who has it",
        documented: &[
            "https://docs.gitlab.com/api/merge_requests/#merge-a-merge-request",
            "https://docs.gitlab.com/user/project/repository/branches/protected/#push-and-merge-permissions",
            SCOPES,
        ],
        when: HERALD_RUNS,
        job: Job::Apart,
        calls: &[call(
            Method::Put,
            "/api/v4/projects/{}/merge_requests/{}/merge",
        )],
    },
    Permit {
        feature: "retry a failed job, for a merge queue's retries and `herald rerun --apply`",
        platform_permission: &[
            "`api`, with the Developer, Maintainer or Owner role, allowed to merge or push to a protected branch",
        ],
        why: "GitLab's job pages and permissions page name those roles and the protected branch's rule",
        documented: &[
            "https://docs.gitlab.com/api/jobs/#retry-a-job",
            "https://docs.gitlab.com/user/permissions/#project-cicd",
            SCOPES,
        ],
        when: When::Any(&[RETRIES, When::All(&[SIGN_IN, When::Set("write")])]),
        job: Job::Apart,
        calls: &[call(Method::Post, "/api/v4/projects/{}/jobs/{}/retry")],
    },
    Permit {
        feature: "sign an operator or a person in by GitLab's device authorization grant, read the token's information, and revoke it after the one call",
        platform_permission: &[
            "an OAuth application asking the scopes `sign_in.scopes` or `approve_sign_in` name",
        ],
        why: "GitLab's OAuth page sends no token for the grant and gives the token the scopes the application asks; it names no scope for reading a token's information or revoking it",
        documented: &[
            "https://docs.gitlab.com/api/oauth2/#device-authorization-grant-flow",
            "https://docs.gitlab.com/api/oauth2/#retrieve-the-token-information",
            "https://docs.gitlab.com/api/oauth2/#revoke-a-token",
        ],
        when: SIGNED_IN,
        job: Job::Apart,
        calls: &[
            call(Method::Post, "/oauth/authorize_device"),
            call(Method::Post, "/oauth/token"),
            call(Method::Get, "/oauth/token/info"),
            call(Method::Post, "/oauth/revoke"),
        ],
    },
    Permit {
        feature: "sign a viewer in to the status page by GitLab's device authorization grant or authorization code flow, and read with their own token whether they own each project the record names",
        platform_permission: &[
            "an OAuth application asking `read_api`, its redirect URI the callback",
        ],
        why: "GitLab's OAuth page sends no token for either grant and gives the token the scopes the application asks",
        documented: &[
            "https://docs.gitlab.com/api/oauth2/",
            "https://docs.gitlab.com/api/projects/#retrieve-a-project",
        ],
        when: STATUS_SIGN_IN,
        job: Job::Apart,
        calls: &[
            call(Method::Post, "/oauth/authorize_device"),
            call(Method::Post, "/oauth/token"),
            call(Method::Get, "/api/v4/projects/{}"),
        ],
    },
    Permit {
        feature: "read who signed in, whose approve token it is, and who herald's bot is",
        platform_permission: &["`read_user`, `read_api` or `api`"],
        why: "GitLab's scope page gives `read_user` the signed-in user and the read-only endpoints under /users",
        documented: &[
            "https://docs.gitlab.com/api/users/#as-a-regular-user-1",
            "https://docs.gitlab.com/api/users/#retrieve-a-single-user-as-a-regular-user",
            SCOPES,
        ],
        when: When::Any(&[SIGNED_IN, AS_TOKEN, AS_HERALD]),
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/api/v4/user"),
            call(Method::Get, "/api/v4/users/{}"),
        ],
    },
    Permit {
        feature: "read who approved a merge request and its commits, for herald's bot",
        platform_permission: READ,
        why: "GitLab's merge request pages name no role for these beyond viewing the merge request",
        documented: &[
            "https://docs.gitlab.com/api/merge_request_approvals/",
            "https://docs.gitlab.com/api/merge_requests/#retrieve-merge-request-commits",
            SCOPES,
        ],
        when: AS_HERALD,
        job: Job::Apart,
        calls: &[
            call(
                Method::Get,
                "/api/v4/projects/{}/merge_requests/{}/approvals",
            ),
            call(Method::Get, "/api/v4/projects/{}/merge_requests/{}/commits"),
        ],
    },
    Permit {
        feature: "approve a merge request, as the person who pressed Review or as herald's bot",
        platform_permission: &[
            "`api`, with the Planner role or above; Planner and Reporter only where the project allows them to approve",
        ],
        why: "GitLab's permissions page lets the Planner role and above approve, Planner and Reporter only where enabled for the project and Planner not where merge requests are for project members only; herald asks the Developer role of its bot",
        documented: &[
            "https://docs.gitlab.com/api/merge_request_approvals/#approve-merge-request",
            "https://docs.gitlab.com/user/permissions/#project-merge-requests",
            SCOPES,
        ],
        when: APPROVING,
        job: Job::Apart,
        calls: &[call(
            Method::Post,
            "/api/v4/projects/{}/merge_requests/{}/approve",
        )],
    },
];

/// Where a GitLab source calls.
pub(crate) const HOSTS: &[Host] = &[
    Host {
        origin: "{api=https://gitlab.com/api/v4}",
        when: When::Always,
    },
    Host {
        origin: "{sign_in.web=https://gitlab.com}",
        when: SIGN_IN,
    },
    Host {
        origin: "{approve_sign_in.web=https://gitlab.com}",
        when: APPROVE_SIGN_IN,
    },
    Host {
        origin: "the web root `[status] sign_in.web` names, else the API's",
        when: STATUS_SIGN_IN,
    },
];

/// What a GitLab source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "the token as `Authorization: Bearer`, or a CI job's as `JOB-TOKEN`, `Accept: application/json` and herald's `User-Agent`",
    "the project's or group's path, and a merge request's, tag's, pipeline's or job's number or name, in the path",
    "a GraphQL query and its variables, naming the project or group",
    "the validators GitLab last answered, so an unchanged answer costs nothing",
    "a webhook's URL and its secret token, sealed, where herald adds one",
    "a merge request's head commit, where herald adds it to a merge train, merges or approves it",
    "a device grant's client id and device code, and the token it revokes",
    "a status page sign-in's client id and device code, or its client secret, code and PKCE verifier, sent to the web root alone",
];
