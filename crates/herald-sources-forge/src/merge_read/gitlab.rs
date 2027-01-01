//! A merge queue's reads on GitLab.com, GitLab Self-Managed and Dedicated.

use std::collections::BTreeSet;

use herald_core::merging::{Check, CheckState};
use herald_kinds::{Branched, Holds, Proved, Queued, Unpolled};
use jiff::SignedDuration;
use lunarlight_forge::{HeadPipeline, MergeTrains, On, PushRecord, QueueEntry};
use lunarlight_http::DynHttp;
use serde::Deserialize;

use super::asking::{MOST_LISTED, PULL};
use super::{Actor, ForgeMergeReader, Opened, Push, Pushes, Review, Reviews};
use crate::described::seen_by;
use crate::forge::whole;
use crate::queue::{PIPELINE, PIPELINE_FAILED, PIPELINE_PASSED};
use crate::roles::role_of;

/// The merge states that leave the answer to the queue's own weighing:
/// GitLab still working it out, its pipeline or status checks still to
/// pass, or a rebase the queue makes.
const UNSETTLED: [&str; 8] = [
    "checking",
    "unchecked",
    "preparing",
    "approvals_syncing",
    "ci_still_running",
    "ci_must_pass",
    "status_checks_must_pass",
    "need_rebase",
];

/// The merge state of a merge request that can merge.
const MERGEABLE: &str = "mergeable";

/// GitLab's system note of an approval.
const APPROVED: &str = "approved this merge request";

/// What a merge request's car on the merge train is called in an error.
const CAR: &str = "the merge request's car on the merge train";

/// What the listing of a branch's merge train is called in an error.
const TRAIN: &str = "the branch's merge train";

/// GitLab's system note of an approval taken back.
const UNAPPROVED: &str = "unapproved this merge request";

/// Why herald hands nothing to a project's merge train where they are off.
const TRAINS_OFF: &str = "merge trains are off on the project; GitLab has them on Premium and Ultimate, turned on under Settings > Merge requests";

/// What GitLab's count of a merge request's files is called in an error.
const COUNT: &str = "the count of the files a merge request changes";

/// What the listing of a head's commit statuses is called in an error.
const STATUSES: &str = "the head's commit statuses";

/// The state of a job a person starts by hand.
const MANUAL: &str = "manual";

/// Whether merge request `number` is on the merge train, or set to join
/// it once its pipeline succeeds.
pub(super) async fn queued(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    number: u64,
) -> Result<bool, Unpolled> {
    let repository = reader.repository()?;
    let car = reader.asked(http, CAR, repository.car(number)).await?;
    if car.is_some() {
        return Ok(true);
    }
    let pull = reader.needed(http, PULL, repository.pull(number)).await?;
    Ok(pull.auto_merge() == Some(true))
}

/// The open merge requests into `branch` on its merge train, or set to
/// join it once their pipeline succeeds: those the train lists as to be
/// merged, and those GitLab says are set to auto-merge.
pub(super) async fn in_queue(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    branch: &str,
) -> Result<Vec<u64>, Unpolled> {
    let asked = reader.repository()?.queue(branch);
    let cars = reader.listed(http, TRAIN, asked).await?;
    if !cars.whole() {
        return Err(Unpolled::Unreadable(format!(
            "more than {MOST_LISTED} merge requests are on the branch's merge train, and herald reads no more"
        )));
    }
    let opened = reader.opened(http, branch).await?;
    let joining = opened
        .iter()
        .filter(|opened| opened.pull.auto_merge() == Some(true))
        .map(|opened| opened.pull.number());
    Ok(cars
        .items()
        .iter()
        .map(QueueEntry::number)
        .chain(joining)
        .collect())
}

/// The role `actor` holds on the project, directly or through a group;
/// none where they are no member, or GitLab named no id.
pub(super) async fn role(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    actor: &Actor,
) -> Result<Holds, Unpolled> {
    let Some(id) = actor.id else {
        return Ok(Holds::Unsaid);
    };
    let asked = reader.repository()?.member_access(id);
    let member = reader.asked(http, "a person's role", asked).await?;
    Ok(member
        .and_then(|member| role_of(member.level()))
        .map_or(Holds::Nothing, Holds::Role))
}

/// The id of the GitLab account whose username is `login`, which GitLab
/// matches without regard to case; none where it names no such account.
pub(super) async fn account(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    login: &str,
) -> Result<Option<u64>, Unpolled> {
    let username = whole(login, "login")?;
    let request = reader.origin.rooted(
        &format!("/users?username={username}"),
        reader.token.as_ref(),
    );
    let accounts: Option<Vec<Account>> = reader.read(http, request, "an account").await?;
    Ok(accounts
        .unwrap_or_default()
        .into_iter()
        .find(|account| account.username.eq_ignore_ascii_case(login))
        .map(|account| account.id))
}

/// An account, as GitLab lists users.
#[derive(Deserialize)]
struct Account {
    id: u64,
    username: String,
}

/// How many files a merge request changes, as GitLab counts them.
#[derive(Deserialize)]
struct Counted {
    changes_count: Option<String>,
}

/// Whether the `listed` files of the merge request `number` are every one
/// it changes, by GitLab's count of them: GitLab lists no more than its
/// operator's limits of a diff and does not say so there, while its count
/// is then no number, such as `1000+`. Not where it gives no count, as
/// while it is working one out.
pub(super) async fn listed_all(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (number, listed): (u64, usize),
) -> Result<bool, Unpolled> {
    let path = format!("/merge_requests/{number}");
    let request = reader.origin.get(&path, reader.token.as_ref())?;
    let read: Option<Counted> = reader.read(http, request, COUNT).await?;
    Ok(read
        .and_then(|counted| counted.changes_count)
        .and_then(|count| count.parse::<usize>().ok())
        .is_some_and(|count| count <= listed))
}

/// The diff versions of the merge request `opened`, each a push to its
/// head: none where GitLab holds more than herald reads.
async fn versions(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    opened: &Opened,
) -> Result<Option<Vec<PushRecord>>, Unpolled> {
    let asked = reader.repository()?.pushes(&opened.pull);
    let listed = reader
        .needed(http, "merge request's diff versions", asked)
        .await?;
    Ok(listed.whole().then(|| listed.into_items()))
}

/// The pushes GitLab's diff versions of the merge request `opened` record,
/// oldest first, each with the head the one before it left: none where
/// herald did not read every version.
pub(super) async fn pushes(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    opened: &Opened,
) -> Result<Pushes, Unpolled> {
    let Some(mut versions) = versions(reader, http, opened).await? else {
        return Ok((Vec::new(), false));
    };
    versions.sort_by_key(PushRecord::at);
    let mut left = None;
    let pushes = versions
        .iter()
        .map(|version| Push {
            at: version.at(),
            before: std::mem::replace(&mut left, version.after().map(ToOwned::to_owned)),
        })
        .collect();
    Ok((pushes, true))
}

/// The base branch `branch`: the project's visibility, the branch's head,
/// the pipeline where the project requires one to pass, and whether merge
/// trains are on, where GitLab says.
pub(super) async fn branch(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    branch: &str,
) -> Result<Branched, Unpolled> {
    let repository = reader.repository()?;
    let project = reader
        .needed(http, "project", Ok(repository.details()))
        .await?;
    let found = reader
        .needed(http, "branch", repository.branch(branch))
        .await?;
    let trains = project.merge_trains();
    let queue = trains.as_ref().map(MergeTrains::enabled);
    Ok(Branched {
        visibility: seen_by(project.visibility()),
        head: found.sha().to_owned(),
        required: if project.pipeline_must_succeed() == Some(true) {
            vec![PIPELINE.to_owned()]
        } else {
            Vec::new()
        },
        queue,
        queued: Queued {
            unhanded: (queue == Some(false)).then(|| TRAINS_OFF.to_owned()),
            only: trains.is_some_and(|trains| trains.enabled() && trains.enforced()),
            method: None,
        },
        whole: true,
    })
}

/// The commit statuses on the head `head` outside its head pipeline
/// `piped`, each a check of its own, as the external services and other
/// pipelines that set them name it, with whether they were read whole.
async fn outside(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (head, piped): (&str, Option<&HeadPipeline>),
) -> Result<(Vec<Check>, bool), Unpolled> {
    let repository = reader.repository()?;
    let all = reader
        .listed(http, STATUSES, repository.checks(head))
        .await?;
    let mut whole = all.whole();
    let mut inside = BTreeSet::new();
    if let Some(pipeline) = piped {
        let asked = repository.pipeline_checks(head, pipeline.id());
        let listed = reader.listed(http, STATUSES, asked).await?;
        whole &= listed.whole();
        inside.extend(
            listed
                .items()
                .iter()
                .filter_map(lunarlight_forge::Check::id),
        );
    }
    let checks = all
        .items()
        .iter()
        .filter(|check| check.id().is_none_or(|id| !inside.contains(&id)))
        .map(|check| Check {
            name: check.name().to_owned(),
            state: stated(check),
        })
        .collect();
    Ok((checks, whole))
}

/// How the commit status `status` stands: one whose failure GitLab allows,
/// or a job left to start by hand that allows it, has passed.
fn stated(status: &lunarlight_forge::Check) -> CheckState {
    let state = piped(status.said());
    if status.allowed_to_fail() && (state == CheckState::Failed || status.said() == MANUAL) {
        CheckState::Passed
    } else {
        state
    }
}

/// What proves the merge request `number`, its head `head`, green on
/// `branched`: whether its source branch has fallen behind, GitLab's merge
/// state, its head's pipeline, and every commit status on its head outside
/// that pipeline.
pub(super) async fn proved(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (number, head): (u64, &str),
    branched: &Branched,
) -> Result<Proved, Unpolled> {
    let asked = reader.repository()?.pull_detailed(number);
    let pull = reader.needed(http, "merge request", asked).await?;
    let piped_head = pull
        .head_pipeline()
        .filter(|pipeline| pipeline.sha() == head);
    let (statused, whole) = outside(reader, http, (head, piped_head)).await?;
    let mut checks: Vec<Check> = piped_head
        .iter()
        .map(|pipeline| Check {
            name: PIPELINE.to_owned(),
            state: piped(pipeline.status()),
        })
        .collect();
    checks.extend(statused);
    Ok(Proved {
        whole: branched.whole && whole,
        up_to_date: pull.diverged() == Some(0),
        checks,
        required: branched.required.clone(),
        clean: pull.conflicts().map(|conflicts| !conflicts),
        mergeable: mergeable(pull.merge_state()),
    })
}

/// How a pipeline in the state `status` stands.
fn piped(status: &str) -> CheckState {
    if PIPELINE_PASSED.contains(&status) {
        CheckState::Passed
    } else if PIPELINE_FAILED.contains(&status) {
        CheckState::Failed
    } else {
        CheckState::Pending
    }
}

/// Whether GitLab's detailed merge state `state` says the merge request
/// can merge; none while it is unsettled.
fn mergeable(state: Option<&str>) -> Option<bool> {
    match state? {
        MERGEABLE => Some(true),
        state if UNSETTLED.contains(&state) => None,
        _ => Some(false),
    }
}

/// The approvals of `pull`, oldest first, each bound to the head of the
/// merge request's latest diff version where GitLab's own system note of
/// it came more than `skew` after that version, by GitLab's clock, and to
/// no head otherwise, so an approval given before the last push proves
/// nothing.
pub(super) async fn reviews(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (opened, skew): (&Opened, SignedDuration),
) -> Result<Reviews, Unpolled> {
    let versions = versions(reader, http, opened).await?.unwrap_or_default();
    let latest = versions.iter().max_by_key(|version| version.at());
    let asked = reader
        .repository()?
        .comments(On::Pull(opened.pull.number()));
    let what = "a merge request's approvals";
    let notes = reader.listed(http, what, asked).await?;
    let reviews = notes
        .items()
        .iter()
        .filter(|note| note.system())
        .filter_map(|note| {
            let approves = match note.body() {
                APPROVED => true,
                UNAPPROVED => false,
                _ => return None,
            };
            let pushed_before = |version: &&PushRecord| {
                version
                    .at()
                    .checked_add(skew)
                    .is_ok_and(|bound| note.created() > bound)
            };
            Some(Review {
                commit: latest
                    .filter(pushed_before)
                    .and_then(|version| version.after())
                    .map(ToOwned::to_owned),
                by: note.author()?.into(),
                approves: Some(approves),
            })
        })
        .collect();
    Ok((reviews, notes.whole()))
}

#[cfg(test)]
mod tests;
