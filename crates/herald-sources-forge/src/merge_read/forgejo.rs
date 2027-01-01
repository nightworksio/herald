//! A merge queue's reads on Forgejo and Gitea, such as Codeberg.

use herald_core::Glob;
use herald_core::merging::{Check, CheckState};
use herald_kinds::{Branched, Holds, Proved, Queued, Unpolled};
use lunarlight_http::DynHttp;

use super::asking::there;
use super::{Actor, ForgeMergeReader, Opened, Pushes, Reviews};
use crate::described::seen_by;
use crate::roles::forgejo_role;

/// The states of a commit status that pass.
const PASSING: [&str; 2] = ["success", "skipped"];

/// The state of a commit status still running.
const PENDING: &str = "pending";

/// The review states that neither approve nor ask for changes.
const NEUTRAL: [&str; 3] = ["COMMENT", "PENDING", "REQUEST_REVIEW"];

/// The role `actor` holds on the repository; none where Forgejo knows no
/// such person.
pub(super) async fn role(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    actor: &Actor,
) -> Result<Holds, Unpolled> {
    let asked = reader.repository()?.permission(&actor.login);
    let read = reader.asked(http, "a person's role", asked).await?;
    Ok(read
        .and_then(|permission| forgejo_role(permission.said()))
        .map_or(Holds::Nothing, Holds::Role))
}

/// The pushes the timeline of the pull request `opened` records, each
/// forced one with the head it moved from; none where the timeline was
/// cut, since it lists oldest first and a cut drops the newest.
pub(super) async fn pushes(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    opened: &Opened,
) -> Result<Pushes, Unpolled> {
    let asked = reader.repository()?.pushes(&opened.pull);
    let listed = reader
        .listed(http, "a pull request's timeline", asked)
        .await?;
    if !listed.whole() {
        return Ok((Vec::new(), false));
    }
    Ok((listed.items().iter().map(Into::into).collect(), true))
}

/// The base branch `branch`: the repository's visibility, the branch's
/// head and the status checks its protection requires; Forgejo and Gitea
/// have no merge queue.
pub(super) async fn branch(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    branch: &str,
) -> Result<Branched, Unpolled> {
    let repository = reader.repository()?;
    let details = reader
        .needed(http, "repository", Ok(repository.details()))
        .await?;
    let found = reader
        .needed(http, "branch", repository.required_checks(branch))
        .await?;
    Ok(Branched {
        visibility: seen_by(details.visibility()),
        head: there(found.head().map(ToOwned::to_owned), "head of the branch")?,
        required: found.checks().to_vec(),
        queue: Some(false),
        queued: Queued::default(),
        whole: true,
    })
}

/// What proves the pull request `number`, its head `head`, green on
/// `branched`: whether its merge base is the base's head, whether Forgejo
/// says it merges, and its head's statuses.
pub(super) async fn proved(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (number, head): (u64, &str),
    branched: &Branched,
) -> Result<Proved, Unpolled> {
    let repository = reader.repository()?;
    let pull = reader
        .needed(http, "pull request", repository.pull(number))
        .await?;
    let stated = reader
        .needed(http, "head's statuses", repository.checks(head))
        .await?;
    let checks: Vec<Check> = stated
        .items()
        .iter()
        .map(|status| Check {
            state: if PASSING.contains(&status.said()) {
                CheckState::Passed
            } else if status.said() == PENDING {
                CheckState::Pending
            } else {
                CheckState::Failed
            },
            name: status.name().to_owned(),
        })
        .collect();
    Ok(Proved {
        whole: branched.whole && stated.whole(),
        up_to_date: pull.merge_base() == Some(branched.head.as_str()),
        required: required(&branched.required, &checks),
        checks,
        clean: pull.mergeable(),
        mergeable: pull.mergeable(),
    })
}

/// The names of `checks` each of the patterns `patterns` requires, a
/// pattern no check matches kept as itself, so it is missing.
fn required(patterns: &[String], checks: &[Check]) -> Vec<String> {
    let mut names = Vec::new();
    for pattern in patterns {
        let matched: Vec<String> = Glob::new(pattern).map_or_else(
            |_| Vec::new(),
            |glob| {
                checks
                    .iter()
                    .filter(|check| glob.matches(&check.name))
                    .map(|check| check.name.clone())
                    .collect()
            },
        );
        if matched.is_empty() {
            names.push(pattern.clone());
        } else {
            names.extend(matched);
        }
    }
    names.sort();
    names.dedup();
    names
}

/// The reviews of pull request `number`, oldest first: a dismissed review,
/// or a state the forge names that herald does not know, counts as asking
/// for changes.
pub(super) async fn reviews(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    number: u64,
) -> Result<Reviews, Unpolled> {
    reader.reviewed(http, number, &NEUTRAL).await
}

#[cfg(test)]
mod tests;
