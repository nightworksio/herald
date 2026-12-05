//! A merge queue's reads on GitLab.com, GitLab Self-Managed and Dedicated.

use herald_core::merging::{Check, CheckState};
use herald_kinds::{Branched, Entered, Holds, Proved, Queued, Unpolled};
use herald_ports::{DynHttp, Erased};
use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;

use super::{
    Actor, ForgeMergeReader, MOST_MARKS, MOST_OPENED, Mark, Opened, Push, Pushes, Review, Reviews,
    Said, label_actor,
};
use crate::forge::whole;
use crate::owner::named as visibility_named;
use crate::queue::{PIPELINE, PIPELINE_FAILED, PIPELINE_PASSED};
use crate::roles::gitlab_role;

/// The most diff versions one merge request's read takes.
const MOST_VERSIONS: usize = 100;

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

/// What a merge request read on its own is called in an error.
const MERGE: &str = "the merge request";

/// What a merge request's car on the merge train is called in an error.
const CAR: &str = "the merge request's car on the merge train";

/// The state of an open merge request.
const OPENED: &str = "opened";

/// What the listing of a branch's merge train is called in an error.
const TRAIN: &str = "the branch's merge train";

/// GitLab's system note of an approval taken back.
const UNAPPROVED: &str = "unapproved this merge request";

/// The levels of GitLab's merge train enforcement at which it refuses
/// every merge but the train's.
const ENFORCED: [&str; 2] = ["enforce_for_all_users", "enforce_with_owner_override"];

/// Why herald hands nothing to a project's merge train where they are off.
const TRAINS_OFF: &str = "merge trains are off on the project; GitLab has them on Premium and Ultimate, turned on under Settings > Merge requests";

/// The most commit statuses one head's read takes.
const MOST_STATUSES: usize = 100;

/// What the listing of a head's commit statuses is called in an error.
const STATUSES: &str = "the head's commit statuses";

/// The state of a job a person starts by hand.
const MANUAL: &str = "manual";

#[derive(Deserialize)]
struct User {
    id: u64,
    username: String,
}

impl From<User> for Actor {
    fn from(user: User) -> Self {
        Self {
            login: user.username,
            id: Some(user.id),
        }
    }
}

#[derive(Deserialize)]
struct Merge {
    iid: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: Option<String>,
    web_url: String,
    #[serde(default)]
    draft: bool,
    sha: String,
    author: Option<User>,
    #[serde(default)]
    labels: Vec<String>,
    source_branch: Option<String>,
    source_project_id: Option<u64>,
    target_project_id: Option<u64>,
    #[serde(default)]
    state: String,
    target_branch: Option<String>,
    #[serde(default, rename = "merge_when_pipeline_succeeds")]
    when_pipeline_succeeds: bool,
}

impl From<Merge> for Opened {
    fn from(merge: Merge) -> Self {
        Self {
            number: merge.iid,
            title: merge.title,
            body: merge.description.unwrap_or_default(),
            url: merge.web_url,
            id: None,
            draft: merge.draft,
            head: merge.sha,
            author: merge.author.map(|user| user.username),
            bot: None,
            forked: merge
                .source_project_id
                .zip(merge.target_project_id)
                .map(|(source, target)| source != target),
            labels: merge.labels,
            head_repository: None,
            head_branch: merge.source_branch,
        }
    }
}

/// A merge request's car on the merge train, of which nothing is read.
#[derive(Deserialize)]
struct Car {}

/// A car on a merge train as GitLab lists it: the merge request it holds.
#[derive(Deserialize)]
struct Listed {
    merge_request: Option<Iid>,
}

#[derive(Deserialize)]
struct Iid {
    iid: u64,
}

#[derive(Deserialize)]
struct Label {
    name: String,
}

#[derive(Deserialize)]
struct LabelEvent {
    #[serde(default)]
    id: Option<u64>,
    user: Option<User>,
    created_at: Timestamp,
    label: Option<Label>,
    action: String,
}

#[derive(Deserialize)]
struct Note {
    #[serde(default)]
    id: Option<u64>,
    author: Option<User>,
    #[serde(default)]
    body: String,
    created_at: Timestamp,
    updated_at: Timestamp,
    #[serde(default)]
    system: bool,
}

#[derive(Deserialize)]
struct Member {
    access_level: u64,
}

#[derive(Clone, Deserialize)]
struct Version {
    head_commit_sha: String,
    created_at: Timestamp,
}

#[derive(Deserialize)]
struct Project {
    visibility: String,
    merge_trains_enabled: Option<bool>,
    merge_train_enforcement: Option<String>,
    #[serde(default)]
    only_allow_merge_if_pipeline_succeeds: bool,
}

#[derive(Deserialize)]
struct Commit {
    id: String,
}

#[derive(Deserialize)]
struct Branch {
    commit: Commit,
}

#[derive(Deserialize)]
struct Pipeline {
    id: u64,
    sha: String,
    status: String,
}

#[derive(Deserialize)]
struct Status {
    id: u64,
    name: String,
    #[serde(rename = "status")]
    state: String,
    #[serde(default)]
    allow_failure: bool,
}

#[derive(Deserialize)]
struct Detailed {
    #[serde(rename = "detailed_merge_status")]
    status: Option<String>,
    diverged_commits_count: Option<u64>,
    has_conflicts: Option<bool>,
    head_pipeline: Option<Pipeline>,
}

/// The open merge requests into `branch`, at most [`MOST_OPENED`].
pub(super) async fn opened(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    branch: &str,
) -> Result<Vec<Opened>, Unpolled> {
    let target = herald_core::unreserved(branch);
    let ask = |query: &str| {
        reader.get(&format!(
            "/merge_requests?state=opened&target_branch={target}&{query}"
        ))
    };
    let merges: Vec<Merge> = reader.opened(http, &ask).await?;
    Ok(merges.into_iter().map(Opened::from).collect())
}

/// The merge request `number`, where it is open into `branch`.
pub(super) async fn one(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    (branch, number): (&str, u64),
) -> Result<Option<Opened>, Unpolled> {
    let merge: Option<Merge> = reader
        .read(
            http,
            reader.get(&format!("/merge_requests/{number}"))?,
            MERGE,
        )
        .await?;
    Ok(merge
        .filter(|merge| merge.state == OPENED && merge.target_branch.as_deref() == Some(branch))
        .map(Opened::from))
}

/// Whether merge request `number` is on the merge train, or set to join
/// it once its pipeline succeeds.
pub(super) async fn queued(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    number: u64,
) -> Result<bool, Unpolled> {
    let train = reader.get(&format!("/merge_trains/merge_requests/{number}"))?;
    if reader.read::<Car>(http, train, CAR).await?.is_some() {
        return Ok(true);
    }
    let merge: Merge = reader
        .needed(
            http,
            reader.get(&format!("/merge_requests/{number}"))?,
            MERGE,
        )
        .await?;
    Ok(merge.when_pipeline_succeeds)
}

/// The open merge requests into `branch` on its merge train, or set to
/// join it once their pipeline succeeds: those the train lists as to be
/// merged, and those GitLab says are set to auto-merge.
pub(super) async fn in_queue(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    branch: &str,
) -> Result<Vec<u64>, Unpolled> {
    let target = herald_core::unreserved(branch);
    let ask = |query: &str| reader.get(&format!("/merge_trains/{target}?scope=active&{query}"));
    let (cars, whole): (Vec<Listed>, bool) = reader.paged(http, &ask, (MOST_OPENED, TRAIN)).await?;
    if !whole {
        return Err(Unpolled::Unreadable(format!(
            "more than {MOST_OPENED} merge requests are on the branch's merge train, and herald reads no more"
        )));
    }
    let ask = |query: &str| {
        reader.get(&format!(
            "/merge_requests?state=opened&target_branch={target}&{query}"
        ))
    };
    let merges: Vec<Merge> = reader.opened(http, &ask).await?;
    Ok(cars
        .into_iter()
        .filter_map(|car| car.merge_request.map(|merge| merge.iid))
        .chain(
            merges
                .into_iter()
                .filter(|merge| merge.when_pipeline_succeeds)
                .map(|merge| merge.iid),
        )
        .collect())
}

/// The label `label` added to and removed from merge request `number`,
/// each by the user GitLab records, with whether its events were read
/// whole.
pub(super) async fn labelled(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    number: u64,
    label: &str,
) -> Result<(Vec<Mark>, bool), Unpolled> {
    let ask = |query: &str| {
        reader.get(&format!(
            "/merge_requests/{number}/resource_label_events?{query}"
        ))
    };
    let (events, whole): (Vec<LabelEvent>, bool) = reader
        .paged(http, &ask, (MOST_MARKS, "a merge request's label events"))
        .await?;
    let marks = events
        .into_iter()
        .filter(|event| event.label.as_ref().is_some_and(|held| held.name == label))
        .filter_map(|event| {
            let into = match event.action.as_str() {
                "add" => true,
                "remove" => false,
                _ => return None,
            };
            Some(Mark {
                id: event.id,
                by: label_actor(event.user.map(Into::into), into)?,
                at: event.created_at,
                into,
                named: None,
            })
        })
        .collect();
    Ok((marks, whole))
}

/// The comments on merge request `number`, newest first, GitLab's own
/// notes left out, with whether they were read whole.
pub(super) async fn commented(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    number: u64,
) -> Result<(Vec<Said>, bool), Unpolled> {
    let ask = |query: &str| {
        reader.get(&format!(
            "/merge_requests/{number}/notes?sort=desc&order_by=created_at&{query}"
        ))
    };
    let (notes, whole): (Vec<Note>, bool) = reader
        .paged(http, &ask, (MOST_MARKS, "a merge request's comments"))
        .await?;
    let said = notes
        .into_iter()
        .filter(|note| !note.system)
        .filter_map(|note| {
            Some(Said {
                id: note.id,
                by: note.author?.into(),
                at: note.created_at,
                body: note.body,
                edited: note.updated_at != note.created_at,
            })
        })
        .collect();
    Ok((said, whole))
}

/// The role `actor` holds on the project, directly or through a group;
/// none where they are no member, or GitLab named no id.
pub(super) async fn role(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    actor: &Actor,
) -> Result<Holds, Unpolled> {
    let Some(id) = actor.id else {
        return Ok(Holds::Unsaid);
    };
    let request = reader.get(&format!("/members/all/{id}"))?;
    let member: Option<Member> = reader.read(http, request, "a person's role").await?;
    Ok(member
        .and_then(|member| gitlab_role(member.access_level))
        .map_or(Holds::Nothing, Holds::Role))
}

/// The id of the GitLab account whose username is `login`, which GitLab
/// matches without regard to case; none where it names no such account.
pub(super) async fn account(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    login: &str,
) -> Result<Option<u64>, Unpolled> {
    let username = whole(login, "login")?;
    let request = reader.rooted(&format!("/users?username={username}"));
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

/// The pushes GitLab's diff versions of merge request `number` record,
/// each with the head the one before it left.
pub(super) async fn pushes(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    number: u64,
) -> Result<Pushes, Unpolled> {
    let request = reader.get(&format!(
        "/merge_requests/{number}/versions?per_page={MOST_VERSIONS}"
    ))?;
    let versions: Vec<Version> = reader
        .needed(http, request, "merge request's diff versions")
        .await?;
    Ok(versioned(versions))
}

/// The pushes `versions` record, oldest first, and whether they are every
/// one: none where GitLab may hold more than it listed, since it does not
/// say which it leaves out.
fn versioned(mut versions: Vec<Version>) -> Pushes {
    let whole = versions.len() < MOST_VERSIONS;
    if !whole {
        return (Vec::new(), false);
    }
    versions.sort_by_key(|version| version.created_at);
    let mut before = None;
    let pushes = versions
        .into_iter()
        .map(|version| Push {
            at: version.created_at,
            before: before.replace(version.head_commit_sha),
        })
        .collect();
    (pushes, whole)
}

/// The base branch `branch`: the project's visibility, the branch's head,
/// the pipeline where the project requires one to pass, and whether merge
/// trains are on, where GitLab says.
pub(super) async fn branch(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    branch: &str,
) -> Result<Branched, Unpolled> {
    let project: Project = reader.needed(http, reader.get("")?, "project").await?;
    let name = herald_core::unreserved(branch);
    let found: Branch = reader
        .needed(
            http,
            reader.get(&format!("/repository/branches/{name}"))?,
            "branch",
        )
        .await?;
    Ok(Branched {
        visibility: visibility_named(&project.visibility),
        head: found.commit.id,
        required: if project.only_allow_merge_if_pipeline_succeeds {
            vec![PIPELINE.to_owned()]
        } else {
            Vec::new()
        },
        queue: project.merge_trains_enabled,
        queued: Queued {
            unhanded: (project.merge_trains_enabled == Some(false)).then(|| TRAINS_OFF.to_owned()),
            only: project.merge_trains_enabled == Some(true)
                && project
                    .merge_train_enforcement
                    .as_deref()
                    .is_some_and(|level| ENFORCED.contains(&level)),
            method: None,
        },
        whole: true,
    })
}

/// The latest commit statuses on `head`, of every pipeline that ran on it,
/// or of the pipeline `pipeline` alone, with whether they were read whole.
async fn statuses(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    (head, pipeline): (&str, Option<u64>),
) -> Result<(Vec<Status>, bool), Unpolled> {
    let sha = crate::forge::named(head, "head")?;
    let only = pipeline.map_or_else(String::new, |id| format!("pipeline_id={id}&"));
    let ask =
        |query: &str| reader.get(&format!("/repository/commits/{sha}/statuses?{only}{query}"));
    reader.paged(http, &ask, (MOST_STATUSES, STATUSES)).await
}

/// The commit statuses on the head `head` outside its head pipeline
/// `piped`, each a check of its own, as the external services and other
/// pipelines that set them name it, with whether they were read whole.
async fn outside(
    reader: &ForgeMergeReader,
    http: &Erased<'_, dyn DynHttp + '_>,
    (head, piped): (&str, Option<&Pipeline>),
) -> Result<(Vec<Check>, bool), Unpolled> {
    let (all, whole) = statuses(reader, http, (head, None)).await?;
    let (inside, inside_whole) = match piped {
        Some(pipeline) => statuses(reader, http, (head, Some(pipeline.id))).await?,
        None => (Vec::new(), true),
    };
    let checks = all
        .into_iter()
        .filter(|status| !inside.iter().any(|held| held.id == status.id))
        .map(|status| Check {
            state: stated(&status),
            name: status.name,
        })
        .collect();
    Ok((checks, whole && inside_whole))
}

/// How the commit status `status` stands: one whose failure GitLab allows,
/// or a job left to start by hand that allows it, has passed.
fn stated(status: &Status) -> CheckState {
    let state = piped(&status.state);
    if status.allow_failure && (state == CheckState::Failed || status.state == MANUAL) {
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
    http: &Erased<'_, dyn DynHttp + '_>,
    (number, head): (u64, &str),
    branched: &Branched,
) -> Result<Proved, Unpolled> {
    let detailed: Detailed = reader
        .needed(
            http,
            reader.get(&format!(
                "/merge_requests/{number}?include_diverged_commits_count=true"
            ))?,
            "merge request",
        )
        .await?;
    let piped_head = detailed
        .head_pipeline
        .filter(|pipeline| pipeline.sha == head);
    let (statused, whole) = outside(reader, http, (head, piped_head.as_ref())).await?;
    let mut checks: Vec<Check> = piped_head
        .iter()
        .map(|pipeline| Check {
            name: PIPELINE.to_owned(),
            state: piped(&pipeline.status),
        })
        .collect();
    checks.extend(statused);
    Ok(Proved {
        whole: branched.whole && whole,
        up_to_date: detailed.diverged_commits_count == Some(0),
        checks,
        required: branched.required.clone(),
        clean: detailed.has_conflicts.map(|conflicts| !conflicts),
        mergeable: mergeable(detailed.status.as_deref()),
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
    http: &Erased<'_, dyn DynHttp + '_>,
    (pull, skew): (&Opened, SignedDuration),
) -> Result<Reviews, Unpolled> {
    let number = pull.number;
    let versions: Vec<Version> = reader
        .needed(
            http,
            reader.get(&format!(
                "/merge_requests/{number}/versions?per_page={MOST_VERSIONS}"
            ))?,
            "merge request's diff versions",
        )
        .await?;
    let latest = versions
        .iter()
        .max_by_key(|version| version.created_at)
        .filter(|_| versions.len() < MOST_VERSIONS)
        .cloned();
    let ask = |query: &str| {
        reader.get(&format!(
            "/merge_requests/{number}/notes?sort=asc&order_by=created_at&{query}"
        ))
    };
    let (notes, whole): (Vec<Note>, bool) = reader
        .paged(http, &ask, (MOST_MARKS, "a merge request's approvals"))
        .await?;
    let reviews = notes
        .into_iter()
        .filter(|note| note.system)
        .filter_map(|note| {
            let approves = match note.body.as_str() {
                APPROVED => true,
                UNAPPROVED => false,
                _ => return None,
            };
            Some(Review {
                commit: latest
                    .as_ref()
                    .filter(|version| {
                        version
                            .created_at
                            .checked_add(skew)
                            .is_ok_and(|bound| note.created_at > bound)
                    })
                    .map(|version| version.head_commit_sha.clone()),
                by: note.author?.into(),
                approves: Some(approves),
            })
        })
        .collect();
    Ok((reviews, whole))
}

#[cfg(test)]
mod tests;
