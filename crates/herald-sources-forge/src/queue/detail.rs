use std::collections::BTreeMap;

use herald_core::{Changed, Checks};
use herald_wire::SourceError;
use lunarlight_forge::{ChangedFile, Check, Listed, Review};
use serde::Deserialize;

use super::{PAGE, failed, trusted};
use crate::Forge;

/// What a pull request's reviews are read as.
pub(super) const REVIEWS: &str = "a pull request's reviews";

/// What a head commit's checks are read as.
pub(super) const CHECKS: &str = "a commit's checks";

/// What the paths a pull request's head changes are read as.
pub(crate) const FILES: &str = "a pull request's changed files";

/// The state a commit status on Forgejo has while it runs.
pub(super) const RUNNING: &str = "pending";

/// The state a check run on GitHub has once it ran.
const COMPLETED: &str = "completed";

/// The path, under a repository on GitHub, of commit `sha`'s check runs.
pub(super) fn runs_path(sha: &str) -> String {
    format!("/commits/{sha}/check-runs?per_page={PAGE}")
}

/// What one review leaves its reviewer's verdict as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Approved,
    Changes,
    Dismissed,
}

/// What `review` leaves its reviewer's verdict as, where it changes it.
fn verdict(review: &Review) -> Option<Verdict> {
    if review.dismissed() {
        return Some(Verdict::Dismissed);
    }
    match review.said() {
        "APPROVED" => Some(Verdict::Approved),
        "CHANGES_REQUESTED" | "REQUEST_CHANGES" => Some(Verdict::Changes),
        _ => None,
    }
}

/// Whether the reviewer of `review` decides on `forge`: on GitHub one whose
/// association is trusted, on Forgejo one whose review is official; `None`
/// where the forge does not say.
fn decides(forge: Forge, review: &Review) -> Option<bool> {
    match forge {
        Forge::Forgejo => review.official(),
        Forge::GitHub | Forge::GitLab => review.association().map(trusted),
    }
}

/// What the reviews `given` on `forge` say, oldest first, each deciding
/// reviewer's last verdict standing; `requested` where a review is asked
/// for and none was given. A verdict whose reviewer the forge does not say
/// decides leaves it unknown.
pub(super) fn reviews(forge: Forge, given: &[Review], requested: bool) -> herald_core::Review {
    let mut standing: BTreeMap<&str, Verdict> = BTreeMap::new();
    for review in given {
        let (Some(reviewer), Some(verdict)) = (review.author(), verdict(review)) else {
            continue;
        };
        match (verdict, decides(forge, review)) {
            (Verdict::Dismissed, _) | (_, Some(true)) => {
                standing.insert(reviewer.login(), verdict);
            }
            (_, Some(false)) => {}
            (_, None) => return herald_core::Review::Unknown,
        }
    }
    let said = |wanted| standing.values().any(|verdict| *verdict == wanted);
    if said(Verdict::Changes) {
        herald_core::Review::ChangesRequested
    } else if said(Verdict::Approved) {
        herald_core::Review::Approved
    } else if requested {
        herald_core::Review::Requested
    } else {
        herald_core::Review::Unasked
    }
}

/// The paths the files `listed` change, or change from: whole where the page
/// is not full and the forge counts no more than it lists (ADR-0063).
pub(super) fn changed(listed: &Listed<ChangedFile>) -> Changed {
    let files = listed.items();
    let more = listed
        .total()
        .is_some_and(|total| u64::try_from(files.len()).is_ok_and(|read| read < total));
    let paths = files
        .iter()
        .flat_map(|file| [Some(file.path()), file.previous()])
        .flatten()
        .map(ToOwned::to_owned)
        .collect();
    Changed {
        paths,
        whole: files.len() < PAGE && !more,
    }
}

#[derive(Deserialize)]
struct Runs {
    #[serde(default)]
    check_runs: Vec<Run>,
}

#[derive(Deserialize)]
struct Run {
    name: String,
    status: String,
    conclusion: Option<String>,
}

/// What checks say, each a name, whether it ran, and whether it failed.
pub(super) fn fold(checks: impl Iterator<Item = (String, bool, bool)>) -> Checks {
    let checks: Vec<(String, bool, bool)> = checks.collect();
    if checks.is_empty() {
        return Checks::Absent;
    }
    let names: Vec<String> = checks
        .iter()
        .filter(|(_, _, failed)| *failed)
        .map(|(name, _, _)| name.clone())
        .collect();
    if !names.is_empty() {
        Checks::Failed(names)
    } else if checks.iter().all(|(_, ran, _)| *ran) {
        Checks::Passed
    } else {
        Checks::Pending
    }
}

/// What GitHub's check runs `body` holds say, parsing no more than `parse`
/// bytes.
pub(super) fn runs(body: &[u8], parse: usize) -> Result<Checks, SourceError> {
    let runs: Runs = herald_wire::read(CHECKS, parse, body)?;
    Ok(fold(runs.check_runs.into_iter().map(|run| {
        let failed = run.conclusion.as_deref().is_some_and(failed);
        (run.name, run.status == COMPLETED, failed)
    })))
}

/// What the statuses `listed` of a commit on Forgejo say.
pub(super) fn statuses(listed: &[Check]) -> Checks {
    fold(listed.iter().map(|status| {
        let said = status.said();
        (status.name().to_owned(), said != RUNNING, failed(said))
    }))
}

#[cfg(test)]
mod tests;
