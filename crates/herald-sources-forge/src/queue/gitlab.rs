use herald_core::{Checks, Mergeable, Review, Turn};
use lunarlight_forge::PullRequest;

use super::listing::{Standing, unreviewed};

/// What GitLab's open merge requests are read as.
pub(super) const WHAT: &str = "GitLab's open merge requests";

/// The one check GitLab's merge requests are read with: the head's
/// pipeline.
pub(crate) const PIPELINE: &str = "pipeline";

/// What GitLab's detailed merge status says of the reviews and checks of a
/// merge request whose review is else `unreviewed`.
fn read_status(status: &str, unreviewed: Review) -> (Review, Checks) {
    match status {
        "mergeable" => (Review::Approved, Checks::Passed),
        "requested_changes" => (Review::ChangesRequested, Checks::Absent),
        "ci_still_running" => (unreviewed, Checks::Pending),
        "ci_must_pass" => (unreviewed, Checks::Failed(vec![PIPELINE.to_owned()])),
        _ => (unreviewed, Checks::Absent),
    }
}

/// The turn GitLab's detailed merge status maps to.
pub(crate) fn forge_turn(status: &str) -> Turn {
    match status {
        "mergeable" => Turn::WaitingOnMerge,
        "draft_status" => Turn::Draft,
        "ci_still_running" | "checking" | "unchecked" | "preparing" | "approvals_syncing" => {
            Turn::WaitingOnChecks
        }
        "ci_must_pass"
        | "conflict"
        | "need_rebase"
        | "requested_changes"
        | "discussions_not_resolved" => Turn::WaitingOnAuthor,
        "not_approved" => Turn::WaitingOnReview,
        _ => Turn::Unknown,
    }
}

/// Where `listed` stands, by GitLab's detailed merge status and whether it
/// says it conflicts.
pub(super) fn standing(listed: &PullRequest) -> Standing {
    let status = listed.merge_state().unwrap_or_default();
    let (review, checks) = read_status(status, unreviewed(listed));
    let mergeable = if listed.conflicts() == Some(true) || status == "conflict" {
        Mergeable::Conflict
    } else if status == "mergeable" {
        Mergeable::Clean
    } else {
        Mergeable::Unknown
    };
    Standing {
        review,
        checks,
        mergeable,
        turn: (!status.is_empty()).then(|| (forge_turn(status), status.to_owned())),
    }
}

#[cfg(test)]
mod tests;
