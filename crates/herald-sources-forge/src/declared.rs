//! What a forge source may do at its forge: each permission, the
//! requests that use it, the hosts it calls and what its requests carry,
//! and when a config needs each (ADR-0100).

use herald_kinds::{Grant, When, call};

pub(crate) mod forgejo;
pub(crate) mod github;
pub(crate) mod gitlab;

/// Where the source, or a repository of its `[repositories]`, takes the
/// `release` signal, which it takes where its signals are not set.
const RELEASES: When = When::Any(&[
    When::Unset("signals"),
    When::Has("signals", "release"),
    When::Has("repositories.*.signals", "release"),
]);
/// Where it takes the `tag` signal.
const TAGS: When = When::Any(&[
    When::Has("signals", "tag"),
    When::Has("repositories.*.signals", "tag"),
]);
/// Where it takes the `package` signal.
const PACKAGES: When = When::Any(&[
    When::Has("signals", "package"),
    When::Has("repositories.*.signals", "package"),
]);
/// Where it reads its packages through the forge's packages API, which
/// `packages_through` names where it is not set.
const LISTED_PACKAGES: When = When::All(&[
    PACKAGES,
    When::Any(&[
        When::Unset("packages_through"),
        When::Is("packages_through", "api"),
    ]),
]);
/// Where it reads the images it names through the container registry.
const PULLED_PACKAGES: When = When::All(&[PACKAGES, When::Is("packages_through", "registry")]);
/// Where it reads them on ghcr.io with its token: `registry` naming it, or
/// absent beside GitHub's own API.
const GHCR_PULLED_PACKAGES: When = When::All(&[
    PULLED_PACKAGES,
    When::Any(&[When::Set("token"), When::Set("app")]),
    When::Any(&[
        When::Is("registry", "ghcr.io"),
        When::All(&[
            When::Unset("registry"),
            When::Any(&[
                When::Unset("api"),
                When::Is("api", "https://api.github.com"),
            ]),
        ]),
    ]),
]);
/// Where it takes the `alert` signal.
const ALERTS: When = When::Any(&[
    When::Has("signals", "alert"),
    When::Has("repositories.*.signals", "alert"),
]);
/// Where it takes the `pull-request` signal.
const PULLS: When = When::Any(&[
    When::Has("signals", "pull-request"),
    When::Has("repositories.*.signals", "pull-request"),
]);
/// Where it takes the `issue` signal.
const ISSUES: When = When::Any(&[
    When::Has("signals", "issue"),
    When::Has("repositories.*.signals", "issue"),
]);
/// Where it takes the `milestone` signal.
const MILESTONES: When = When::Any(&[
    When::Has("signals", "milestone"),
    When::Has("repositories.*.signals", "milestone"),
]);
/// Where it takes the `deployment` signal.
const DEPLOYMENTS: When = When::Any(&[
    When::Has("signals", "deployment"),
    When::Has("repositories.*.signals", "deployment"),
]);
/// Where it takes the `run` signal.
const RUN: When = When::Any(&[
    When::Has("signals", "run"),
    When::Has("repositories.*.signals", "run"),
]);
/// Where it reads the runs of its workflows or pipelines, which `runs.from`
/// takes where it is not set.
const RUNS: When = When::All(&[
    RUN,
    When::Any(&[When::Unset("runs.from"), When::Has("runs.from", "actions")]),
]);
/// Where it polls an owner's repositories.
const OWNER: When = When::Set("owner");
/// Where a view naming it is watched.
const VIEW: When = When::Set("view");
/// Where a watched view naming it reads an owner's pull requests.
const OWNER_VIEW: When = When::All(&[VIEW, OWNER]);
/// Where a watched view shows its advisories overview.
const ADVISORIES: When = When::Has("view.overviews", "advisories");
/// Where a watched view shows its capacity overview.
const CAPACITY: When = When::Has("view.overviews", "capacity");
/// Where a watched view reads the files its pull requests change: for its
/// conflicts, or areas the source or a repository of it names.
const FILES: When = When::All(&[
    VIEW,
    When::Any(&[
        When::Is("view.conflicts", "true"),
        When::Set("areas"),
        When::Set("repositories.*.areas"),
    ]),
]);
/// Where a watched view names its areas by CODEOWNERS.
const CODEOWNERS: When = When::All(&[
    VIEW,
    When::Any(&[
        When::Is("areas", "codeowners"),
        When::Has("repositories.*.areas", "codeowners"),
    ]),
]);
/// Where a watched view reads its teams from the forge.
const TEAMS: When = When::All(&[VIEW, When::Is("teams", "forge")]);
/// Where a watched view's release is held back by its base branch, which
/// holds it back where its blockers are not set.
const BASE: When = When::All(&[
    When::Set("view.release"),
    When::Any(&[
        When::Unset("view.release.blocked_by"),
        When::Has("view.release.blocked_by", "base"),
    ]),
]);
/// Where a watched view's release shows its milestone's header, which it
/// shows where `header` is not set.
const HEADER: When = When::All(&[
    When::Set("view.release.milestone"),
    When::Any(&[
        When::Unset("view.release.header"),
        When::Is("view.release.header", "true"),
    ]),
]);
/// Where a watched view's release shows its milestone's issues as rows.
const ISSUE_ROWS: When = When::All(&[
    When::Set("view.release.milestone"),
    When::Is("view.release.rows", "issues"),
]);
/// Where a rule watching a view naming it plans re-runs of flaky checks.
const FLAKY: When = When::Is("rule.flaky.rerun", "true");
/// Where a merge queue merges in it.
const MERGE_QUEUE: When = When::Set("merge_queue");
/// Where a merge queue merging in it hands pull requests to the forge's
/// own queue, which it does where `runs` is not set.
const FORGE_RUNS: When = When::All(&[
    MERGE_QUEUE,
    When::Any(&[
        When::Unset("merge_queue.runs"),
        When::Is("merge_queue.runs", "forge"),
    ]),
]);
/// Where a merge queue merging in it is herald's own.
const HERALD_RUNS: When = When::Is("merge_queue.runs", "herald");
/// Where `herald doctor --online` reads who besides herald may write a
/// repository whose herald queue lets a gesture vouch for herald's own
/// update by the forge's signature.
const WRITERS: When = When::All(&[
    HERALD_RUNS,
    When::Any(&[
        When::Unset("merge_queue.updated"),
        When::Is("merge_queue.updated", "signed"),
    ]),
    When::Depends("`herald doctor --online` being run"),
]);
/// Where a merge queue merging in it re-runs failed jobs.
const RETRIES: When = When::Set("merge_queue.retries");
/// Where the source reads through a GitHub App.
const APP: When = When::Set("app");
/// Where a merge queue merging in it, or the source's re-runs, write
/// through a GitHub App.
const WRITE_APP: When = When::Any(&[When::Set("merge_queue.write.app"), When::Set("write.app")]);
/// Where an operator signs in for `herald rerun --apply`.
const SIGN_IN: When = When::Set("sign_in.client_id");
/// Where a person signs in to approve as themself.
const APPROVE_SIGN_IN: When = When::Set("approve_sign_in");
/// What a GitHub Actions job's `permissions:` grants its own token for
/// reading the owner's packages.
pub(crate) const PACKAGES_JOB: Grant = Grant::Unnamed(
    "GitHub's packages pages name a personal access token (classic) for the REST API for packages, and the endpoints' boxes name no permission, so no page names the `packages` entry for these reads",
);

#[cfg(test)]
mod tests;

/// Each request of `called`, made by a source of `forge` whose API is at
/// `api`, that the forge's table does not declare, each path read as at
/// the forge's default API.
#[cfg(test)]
pub(crate) fn undeclared(forge: crate::Forge, api: &str, called: &[(&str, String)]) -> Vec<String> {
    let (permits, default) = match forge {
        crate::Forge::GitHub => (github::PERMITS, ""),
        crate::Forge::GitLab => (gitlab::PERMITS, "/api/v4"),
        crate::Forge::Forgejo => (forgejo::PERMITS, "/api/v1"),
    };
    let base = herald_testing::path_of(api);
    let base = base.trim_end_matches('/');
    let read: Vec<(&str, String)> = called
        .iter()
        .map(|(method, path)| {
            let at = match path.strip_prefix(base) {
                Some(rest) if !base.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
                    format!("{default}{rest}")
                }
                _ if forge == crate::Forge::GitHub && path == "/api/graphql" => {
                    "/graphql".to_owned()
                }
                _ => path.clone(),
            };
            (*method, at)
        })
        .collect();
    herald_testing::undeclared(&read, |method, path| {
        herald_kinds::declares(permits, method, path)
    })
}

/// Each of `urls` whose path no forge's table declares, by any method,
/// from any of its segments on put after the forge's default API path,
/// whatever base the test's API sits at.
#[cfg(test)]
pub(crate) fn unknown(urls: &[String]) -> Vec<String> {
    urls.iter()
        .filter(|url| {
            let path = herald_testing::path_of(url);
            !path.match_indices('/').any(|(at, _)| {
                [
                    (github::PERMITS, ""),
                    (gitlab::PERMITS, "/api/v4"),
                    (forgejo::PERMITS, "/api/v1"),
                ]
                .iter()
                .any(|(permits, default)| {
                    let at_default = format!("{default}{}", &path[at..]);
                    ["GET", "POST", "PUT", "DELETE"]
                        .iter()
                        .any(|method| herald_kinds::declares(permits, method, &at_default))
                })
            })
        })
        .cloned()
        .collect()
}
