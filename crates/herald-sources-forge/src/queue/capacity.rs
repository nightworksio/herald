//! A view's capacity overview: each repository's CI runs queued and
//! running, read as its forge lists them, and what could not be read with
//! why (ADR-0066).

use herald_core::{Overviews, Running, Unread, Visibility, status};
use herald_kinds::Unpolled;
use herald_wire::SourceError;
use lunarlight_forge::{Listed, Run, RunQuery};
use lunarlight_http::DynHttp;

use super::{Opened, PAGE};
use crate::Forge;
use crate::asked::{allowed, needed};

/// What a listing that filled its page says of the runs it counts.
pub const MORE: &str = "a listing held more than";

/// The most tasks a page of Forgejo's Actions tasks holds.
const FORGEJO_PAGE: usize = 50;

/// What a repository's queued or running workflow runs are read as.
const RUNS: &str = "a repository's queued and running workflow runs";

/// What a repository's pending or running pipelines are read as.
const PIPELINES: &str = "a repository's pending and running pipelines";

/// What a repository's Forgejo Actions tasks are read as.
const TASKS: &str = "a repository's Forgejo Actions tasks";

/// Why a GitHub repository's runs could not be read where it refused.
pub const GITHUB_REFUSED: &str = "the token may not read its Actions runs: a GitHub App or fine-grained token needs Actions: read, a classic token repo (public_repo for a public repository)";

/// Why a GitLab project's pipelines could not be read where it refused.
pub const GITLAB_REFUSED: &str =
    "the token may not read its pipelines: it needs read_api and the Reporter role or higher";

/// Why a Forgejo repository's tasks could not be read where it refused.
pub const FORGEJO_REFUSED: &str =
    "the token may not read its Actions tasks: it needs read access to the repository";

/// Why a Forgejo repository's tasks could not be read where its instance
/// has no API for them.
pub const FORGEJO_UNLISTED: &str =
    "this Forgejo answers no Actions tasks API, so its runs are not counted";

/// Why a repository's runs could not be read where the forge found none of
/// it.
pub const UNSEEN: &str = "the forge found no such repository, or the token may not see it";

/// What Forgejo says of a task that waits for a runner.
const WAITING: &str = "waiting";

/// What Forgejo says of a task that runs.
const RUNNING: &str = "running";

/// One of a repository's listings of runs: the status it asks for, and
/// whether the runs of it are queued. One that asks for none lists
/// Forgejo's tasks, whatever their status.
type Listing = (Option<&'static str>, bool);

/// Each listing of a GitHub repository's runs, those queued first.
const GITHUB: [Listing; 2] = [(Some("queued"), true), (Some("in_progress"), false)];

/// Each listing of a GitLab project's pipelines, those pending first.
const GITLAB: [Listing; 2] = [(Some("pending"), true), (Some("running"), false)];

/// The one listing of a Forgejo repository's tasks.
const FORGEJO: [Listing; 1] = [(None, false)];

/// Why the listing of a repository's runs on `forge` could not be read where
/// it was refused with `status`.
const fn refused(forge: Forge, status: u16) -> &'static str {
    match (forge, status) {
        (Forge::Forgejo, status::NOT_FOUND) => FORGEJO_UNLISTED,
        (_, status::NOT_FOUND) => UNSEEN,
        (Forge::GitHub, _) => GITHUB_REFUSED,
        (Forge::GitLab, _) => GITLAB_REFUSED,
        (Forge::Forgejo, _) => FORGEJO_REFUSED,
    }
}

/// Whether a run started by `event` was started for a pull request.
fn pulled(event: &str) -> bool {
    event.starts_with("pull_request") || event == "merge_request_event"
}

impl Opened<'_> {
    /// What its forge's listing of runs is read as.
    const fn runs_what(&self) -> &'static str {
        match self.origin.forge() {
            Forge::GitHub => RUNS,
            Forge::GitLab => PIPELINES,
            Forge::Forgejo => TASKS,
        }
    }

    /// `run`, queued where `queued` says or on Forgejo where its status does,
    /// seen as `visibility`; none where it is a task of Forgejo's that
    /// neither waits nor runs.
    fn running(
        &self,
        run: &Run,
        queued: bool,
        visibility: Visibility,
    ) -> Result<Option<Running>, SourceError> {
        let (forge, what) = (self.origin.forge(), self.runs_what());
        let queued = match (forge, run.said()) {
            (Forge::Forgejo, WAITING) => true,
            (Forge::Forgejo, RUNNING) => false,
            (Forge::Forgejo, _) => return Ok(None),
            _ => queued,
        };
        let event = match forge {
            Forge::GitLab => run.event(),
            Forge::GitHub | Forge::Forgejo => Some(needed(what, run.event())?),
        };
        Ok(Some(Running {
            repository: self.origin.path().to_owned(),
            visibility,
            id: run.id().to_string(),
            url: needed(what, run.url())?.to_owned(),
            sha: needed(what, run.sha())?.to_owned(),
            pull: event.is_some_and(pulled),
            queued,
            created: needed(what, run.created())?,
        }))
    }

    /// The CI runs of its repository queued and running, seen as
    /// `visibility`, asked through `http`: each run a listing holds, a
    /// listing that filled its page named as holding more than it counts,
    /// and the repository named unread with why where the forge would not
    /// list them, never counted as idle.
    ///
    /// # Errors
    ///
    /// Where a listing could not be asked, or answered what is no listing.
    pub async fn capacity(
        &self,
        http: &(dyn DynHttp + '_),
        visibility: Visibility,
    ) -> Result<Overviews, Unpolled> {
        let path = self.origin.path();
        let unread = |reason: String| Unread {
            repository: path.to_owned(),
            visibility,
            reason,
        };
        let forge = self.origin.forge();
        let (page, listings): (usize, &[Listing]) = match forge {
            Forge::GitHub => (PAGE, &GITHUB),
            Forge::GitLab => (PAGE, &GITLAB),
            Forge::Forgejo => (FORGEJO_PAGE, &FORGEJO),
        };
        let repository = self.origin.paged(self.token, page)?;
        let mut overviews = Overviews::default();
        for (status, queued) in listings {
            let asked = status.map_or_else(
                || repository.tasks(),
                |status| repository.runs(&RunQuery::new().status(status)),
            );
            let listed: Listed<Run> = match allowed(http, self.runs_what(), asked).await? {
                Ok(listed) => listed,
                Err(status) => {
                    return Ok(Overviews {
                        capacity: Some(Vec::new()),
                        unread: vec![unread(refused(forge, status).to_owned())],
                        ..Overviews::default()
                    });
                }
            };
            let runs = listed
                .items()
                .iter()
                .filter_map(|run| self.running(run, *queued, visibility).transpose())
                .collect::<Result<Vec<Running>, _>>()
                .map_err(Unpolled::unreadable)?;
            if listed.items().len() >= page {
                overviews.unread.push(unread(format!(
                    "{MORE} {page} of its runs; only those {page} are counted"
                )));
            }
            overviews.capacity.get_or_insert_default().extend(runs);
        }
        Ok(overviews)
    }
}

/// The overview `all`, each repository's read, holds: every run counted,
/// and every repository that could not be read, or wholly, named with why.
pub(crate) fn counted(all: Vec<Overviews>) -> Overviews {
    let mut overviews = Overviews {
        capacity: Some(Vec::new()),
        ..Overviews::default()
    };
    for read in all {
        overviews.merge(read);
    }
    overviews
}

#[cfg(test)]
mod tests;
