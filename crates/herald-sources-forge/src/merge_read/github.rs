//! A merge queue's reads on GitHub, GitHub Enterprise Server and GHE.com.

use herald_core::Visibility;
use herald_core::merging::{Check, CheckState, Method};
use herald_kinds::{Branched, Holds, Proved, Queued, Unpolled};
use lunarlight_forge::{
    CheckKind, Details, Listed, MergeMethod, OwnerKind, PullRequest, QueueEntry,
};
use lunarlight_http::DynHttp;
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::asking::{MOST_LISTED, there};
use super::{Actor, ForgeMergeReader, Opened, Pushes, Reviews};
use crate::described::seen_by;
use crate::forge::whole;
use crate::roles::GithubPermissions;

/// What a pull request's place in the merge queue is called in an error.
const QUEUE_ENTRY: &str = "the pull request's place in the merge queue";

/// What the listing of a branch's merge queue is called in an error.
const QUEUE_ENTRIES: &str = "the branch's merge queue";

/// What a repository read on its own is called in an error.
const REPOSITORY: &str = "repository";

/// The conclusions of a completed check run that pass.
const PASSING: [&str; 3] = ["success", "neutral", "skipped"];

/// The state of a commit status still running.
const PENDING: &str = "pending";

/// GitHub's merge state of a pull request that conflicts with its base.
const DIRTY: &str = "dirty";

/// The state of a commit status that passed.
const SUCCESS: &str = "success";

/// The mutation that hands a pull request to the merge queue.
const ENQUEUE: &str = "enqueuePullRequest";

/// What the listing of GitHub's GraphQL mutations is called in an error.
const MUTATION_LIST: &str = "the mutations its GraphQL API takes";

/// Each method GitHub's merge queue merges by, as herald names it.
const METHODS: [(MergeMethod, Method); 3] = [
    (MergeMethod::Merge, Method::Merge),
    (MergeMethod::Squash, Method::Squash),
    (MergeMethod::Rebase, Method::Rebase),
];

/// What the rules of a branch's rulesets are called in an error.
const RULES: &str = "a branch's rules";

/// What the listing of those rules is called in an error.
const RULES_LISTED: &str = "listing of a branch's rules";

/// Why herald hands nothing to the merge queue of a personal repository.
const PERSONAL: &str = "GitHub has merge queues on an organization's repositories alone, and this repository is a personal one";

/// Why herald hands nothing to a private repository's merge queue on
/// github.com where no ruleset requires one.
const PRIVATE: &str = "no ruleset on the branch requires a merge queue, and on github.com a private repository has one only where its organization uses GitHub Enterprise Cloud";

/// Why herald hands nothing to the merge queue where no ruleset requires
/// one.
const RULELESS: &str = "no ruleset on the branch requires a merge queue; add one that does";

/// Why herald hands nothing to the merge queue of a server whose GraphQL
/// API lacks the mutation that takes a hand-off.
const UNENQUEUED: &str = "this GitHub Enterprise Server's GraphQL API has no enqueuePullRequest, so herald cannot hand a pull request to its merge queue";

/// The review states that neither approve nor ask for changes.
const NEUTRAL: [&str; 2] = ["COMMENTED", "PENDING"];

#[derive(Deserialize)]
struct Collaborator {
    user: Option<Permitted>,
}

#[derive(Deserialize)]
struct Permitted {
    permissions: Option<GithubPermissions>,
}

/// Whether pull request `number` is in the merge queue, by GitHub's
/// GraphQL API.
pub(super) async fn queued(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    number: u64,
) -> Result<bool, Unpolled> {
    let asked = reader.repository()?.in_merge_queue(number);
    reader
        .asked(http, QUEUE_ENTRY, asked)
        .await?
        .ok_or_else(|| {
            Unpolled::Unreadable(format!(
                "GitHub did not say whether pull request {number} is in the merge queue"
            ))
        })
}

/// The pull requests in `branch`'s merge queue, by GitHub's GraphQL API;
/// none where the branch has no merge queue.
///
/// # Errors
///
/// Where GitHub refuses it, lists fewer than wait in it, or does not show
/// the repository, which its GraphQL API answers as it does no merge queue.
pub(super) async fn in_queue(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    branch: &str,
) -> Result<Vec<u64>, Unpolled> {
    let asked = reader.repository()?.queue(branch);
    let Some(listed) = reader.asked(http, QUEUE_ENTRIES, asked).await? else {
        let asked = reader.repository()?.details();
        reader.needed(http, REPOSITORY, Ok(asked)).await?;
        return Ok(Vec::new());
    };
    let total = there(listed.total(), "count of the branch's merge queue")?;
    let numbers: Vec<u64> = listed.items().iter().map(QueueEntry::number).collect();
    if u64::try_from(numbers.len()).is_ok_and(|read| read < total) {
        return Err(Unpolled::Unreadable(format!(
            "GitHub listed {} of the {total} pull requests in the branch's merge queue",
            numbers.len(),
        )));
    }
    Ok(numbers)
}

/// The role `actor` holds on the repository, by what GitHub says they may
/// do and by no role it names alone; none where it knows no such person.
pub(super) async fn role(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    actor: &Actor,
) -> Result<Holds, Unpolled> {
    let login = whole(&actor.login, "login")?;
    let path = format!("/collaborators/{login}/permission");
    let request = reader.origin.get(&path, reader.token.as_ref())?;
    let read: Option<Collaborator> = reader.read(http, request, "a person's role").await?;
    Ok(match read {
        None => Holds::Nothing,
        Some(Collaborator {
            user: Some(Permitted {
                permissions: Some(permissions),
            }),
        }) => permissions.role().map_or(Holds::Nothing, Holds::Role),
        Some(_) => Holds::Unsaid,
    })
}

/// The pushes GitHub's activity of the repository holding `pull`'s head
/// records to its branch, never taken as every one, as GitHub's activity
/// may be cut by age, so a gesture is placed only after a push it lists:
/// none listed where the head's repository is gone or GitHub would not
/// say.
pub(super) async fn pushes(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    Opened { pull, .. }: &Opened,
) -> Result<Pushes, Unpolled> {
    if pull.head_repository().is_none() || pull.head().is_none() {
        return Ok((Vec::new(), false));
    }
    let asked = reader.repository()?.pushes(pull);
    let listed = reader.asked(http, "a branch's pushes", asked).await?;
    let pushes = listed
        .iter()
        .flat_map(Listed::items)
        .map(Into::into)
        .collect();
    Ok((pushes, false))
}

/// Whether the rules of `branch`'s rulesets are fewer than one listing
/// reads, which Lunarlight's read of what a branch requires does not say.
async fn ruled_whole(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    branch: &str,
) -> Result<bool, Unpolled> {
    let name = whole(branch, "branch")?;
    let ask = |query: &str| {
        let path = format!("/rules/branches/{name}?{query}");
        reader.origin.get(&path, reader.token.as_ref())
    };
    let bound = (MOST_LISTED, RULES_LISTED);
    let read = crate::paging::paged::<IgnoredAny>(http, reader.forge(), &ask, bound).await?;
    let (_, whole) = read.ok_or_else(|| reader.refused(RULES))?;
    Ok(whole)
}

/// The base branch `branch`: the repository's visibility, the branch's
/// head, the checks its protection and its rulesets require, and whether a
/// ruleset sends its merges through GitHub's merge queue, by which method;
/// none said of the queue where classic branch protection, which may hold
/// one GitHub's REST API does not show, protects a branch of an
/// organization's repository. On a GitHub Enterprise Server with a merge
/// queue on the branch, whether its GraphQL API takes `enqueuePullRequest`.
pub(super) async fn branch(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    branch: &str,
) -> Result<Branched, Unpolled> {
    let repository = reader.repository()?;
    let details = reader
        .needed(http, REPOSITORY, Ok(repository.details()))
        .await?;
    let whole = ruled_whole(reader, http, branch).await?;
    let asked = repository.required_checks(branch);
    let found = reader
        .throughout(http, ("branch", "branch's rules"), asked)
        .await?;
    let visibility = seen_by(details.visibility());
    let api = reader.origin.api();
    let why = unqueued(&details, visibility, api);
    let only = found.merge_queue();
    let queue = if only {
        Some(true)
    } else {
        (why == PERSONAL || !found.protected()).then_some(false)
    };
    let mut unhanded = (queue == Some(false)).then(|| why.to_owned());
    if only && herald_wire::github::server(api) {
        let takes = repository.api().graphql_takes(ENQUEUE);
        if !reader.needed(http, MUTATION_LIST, takes).await? {
            unhanded = Some(UNENQUEUED.to_owned());
        }
    }
    let mut required = found.checks().to_vec();
    required.sort();
    Ok(Branched {
        visibility,
        head: there(found.head().map(ToOwned::to_owned), "head of the branch")?,
        required,
        queue,
        queued: Queued {
            unhanded,
            only,
            method: METHODS
                .iter()
                .find(|(named, _)| found.merge_queue_method() == Some(*named))
                .map(|(_, method)| *method),
        },
        whole,
    })
}

/// Why GitHub at `api` has no merge queue on a branch of the repository
/// `details` describes that no ruleset requires one on, as it is
/// `visibility`.
fn unqueued(details: &Details, visibility: Visibility, api: &str) -> &'static str {
    if details.owner_kind() == Some(OwnerKind::User) {
        PERSONAL
    } else if visibility != Visibility::Public
        && api.trim_end_matches('/') == herald_wire::github::API
    {
        PRIVATE
    } else {
        RULELESS
    }
}

/// What proves the pull request `number`, its head `head`, green on
/// `branched`: whether its head holds the base's, what GitHub's merge state
/// says, and the newest check runs and statuses on its head, never whole
/// where GitHub holds more of them than herald reads.
pub(super) async fn proved(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (number, head): (u64, &str),
    branched: &Branched,
) -> Result<Proved, Unpolled> {
    let repository = reader.repository()?;
    let what = "comparison of a head with its base";
    let compared = reader
        .needed(http, what, repository.compare(&branched.head, head))
        .await?;
    let pull = reader
        .needed(http, "pull request", repository.pull(number))
        .await?;
    let what = ("head's check runs", "head's statuses");
    let checked = reader
        .throughout(http, what, repository.checks(head))
        .await?;
    Ok(Proved {
        whole: branched.whole && checked.whole(),
        up_to_date: compared.behind() == Some(0),
        checks: checked.items().iter().map(check).collect(),
        required: branched.required.clone(),
        clean: clean(&pull),
        mergeable: mergeable(pull.merge_state()),
    })
}

/// `check`, one GitHub lists, as herald rules on it: a check run passes by
/// its conclusion once it is done, and a commit status by its state.
fn check(check: &lunarlight_forge::Check) -> Check {
    let done = match check.kind() {
        CheckKind::Run if check.state() == lunarlight_forge::CheckState::Pending => None,
        CheckKind::Run => Some(PASSING.contains(&check.said())),
        _ if check.said() == PENDING => None,
        _ => Some(check.said() == SUCCESS),
    };
    Check {
        name: check.name().to_owned(),
        state: match done {
            None => CheckState::Pending,
            Some(true) => CheckState::Passed,
            Some(false) => CheckState::Failed,
        },
    }
}

/// Whether GitHub says the pull request `merged` merges into its base
/// without a conflict: never where its merge state is dirty; none while
/// GitHub works it out.
fn clean(merged: &PullRequest) -> Option<bool> {
    if merged.merge_state() == Some(DIRTY) {
        return Some(false);
    }
    merged.mergeable()
}

/// Whether GitHub's merge state `state` says the pull request can merge:
/// clean, or held only by checks the queue weighs itself; none while
/// GitHub works it out, or where it is behind, which the queue mends.
fn mergeable(state: Option<&str>) -> Option<bool> {
    match state? {
        "clean" | "has_hooks" | "unstable" => Some(true),
        DIRTY | "blocked" | "draft" => Some(false),
        _ => None,
    }
}

/// The reviews of pull request `number`, oldest first: a state GitHub
/// names that herald does not know counts as asking for changes.
pub(super) async fn reviews(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    number: u64,
) -> Result<Reviews, Unpolled> {
    reader.reviewed(http, number, &NEUTRAL).await
}

#[cfg(test)]
mod tests;
