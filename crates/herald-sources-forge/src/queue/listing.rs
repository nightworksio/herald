//! A pull request as its forge's REST API lists it, and as a view reads it
//! from there.

use herald_core::{Association, Checks, Mergeable, Pull, Review, Turn, Visibility};
use herald_wire::SourceError;
use lunarlight_forge::{Account, PullRequest};

use super::gitlab;
use crate::Forge;
use crate::asked::needed;

/// What GitHub's open pull requests are read as, listed without GraphQL.
pub(super) const GITHUB: &str = "GitHub's listed open pull requests";

/// What Forgejo's open pull requests are read as.
pub(super) const FORGEJO: &str = "Forgejo's open pull requests";

/// Where a listed pull request stands, as far as its listing tells.
pub(super) struct Standing {
    pub(super) review: Review,
    pub(super) checks: Checks,
    pub(super) mergeable: Mergeable,
    /// Whose turn its forge says it is, and the forge's word for it.
    pub(super) turn: Option<(Turn, String)>,
}

/// The review of a pull request no review is read of: requested where a
/// reviewer is asked.
pub(super) fn unreviewed(listed: &PullRequest) -> Review {
    if listed.reviewers().is_empty() {
        Review::Unasked
    } else {
        Review::Requested
    }
}

/// Where `listed` stands on GitHub and Forgejo, whose listings tell of no
/// review and no check.
fn standing(listed: &PullRequest) -> Standing {
    Standing {
        review: unreviewed(listed),
        checks: Checks::Absent,
        mergeable: match listed.mergeable() {
            Some(true) => Mergeable::Clean,
            Some(false) => Mergeable::Conflict,
            None => Mergeable::Unknown,
        },
        turn: None,
    }
}

/// `listed`, read as `what` on `forge`, of `project` at `repository`, seen
/// by `seen`.
///
/// # Errors
///
/// Where the forge does not say when it last changed.
pub(super) fn pull(
    (forge, what): (Forge, &'static str),
    listed: &PullRequest,
    (project, repository): (&str, &str),
    seen: Visibility,
) -> Result<Pull, SourceError> {
    let standing = match forge {
        Forge::GitLab => gitlab::standing(listed),
        Forge::GitHub | Forge::Forgejo => standing(listed),
    };
    let login = |account: &Account| account.login().to_owned();
    Ok(Pull {
        project: project.to_owned(),
        repository: repository.to_owned(),
        visibility: seen,
        number: listed.number(),
        title: listed.title().to_owned(),
        url: listed.url().to_owned(),
        author: listed.author().map(login),
        association: listed.association().and_then(Association::of_github),
        bot: listed.author().is_some_and(Account::bot),
        draft: listed.draft(),
        labels: listed.labels().to_vec(),
        opened: listed.created(),
        updated: needed(what, listed.updated())?,
        review: standing.review,
        reviewers: listed.reviewers().iter().map(login).collect(),
        checks: standing.checks,
        mergeable: standing.mergeable,
        queue: None,
        forge: standing.turn,
        head: listed.head_sha().map(ToOwned::to_owned),
        unread: false,
        base: listed.base().map(ToOwned::to_owned),
        files: None,
        areas: Vec::new(),
        head_branch: listed.head().map(ToOwned::to_owned),
        milestone: listed.milestone().map(ToOwned::to_owned),
        flips: Vec::new(),
    })
}

/// Gives `pull` what `read`, the same pull request read on its own, says of
/// its head, draft, mergeability, requested reviewers and base, where a
/// listing that read none of them found it (ADR-0062).
pub(super) fn head(pull: &mut Pull, read: Pull) {
    pull.head = read.head;
    pull.draft = read.draft;
    pull.mergeable = read.mergeable;
    pull.review = read.review;
    pull.reviewers = read.reviewers;
    pull.base = read.base;
}

#[cfg(test)]
mod tests;
