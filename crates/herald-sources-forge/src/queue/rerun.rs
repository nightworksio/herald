//! A rule's plan to re-run a flaky check: the failed runs on a pull
//! request's head that ran it, each with its failed job of that check and
//! the exact call that re-runs that job alone (ADR-0065, ADR-0068).

use herald_core::Rerun;
use herald_kinds::{Plan, Unpolled};
use lunarlight_forge::{Job, JobQuery, Limits, RunQuery};
use lunarlight_http::DynHttp;

use super::{Opened, PAGE, failed};
use crate::asked::found;
use crate::{Forge, Origin, Token};

/// What a head's failed GitHub Actions runs are read as.
const RUNS: &str = "a head's failed workflow runs";

/// What a run's jobs are read as.
const JOBS: &str = "a workflow run's jobs";

/// What a head's failed GitLab pipelines are read as.
const PIPELINES: &str = "a head's failed pipelines";

/// What a pipeline's failed jobs are read as.
const FAILED_JOBS: &str = "a pipeline's failed jobs";

/// Why a check no failed GitHub Actions run ran cannot be re-run.
pub const NO_RUN: &str =
    "no failed GitHub Actions run on the head ran this check, so herald has nothing to re-run";

/// Why a GitLab merge request with no failed pipeline cannot be re-run.
pub const NO_PIPELINE: &str =
    "no failed pipeline on the head ran this check, so herald has nothing to re-run";

/// Why nothing on Forgejo can be re-run.
pub const UNRERUN: &str = "Forgejo has no API to re-run a run, so re-run it by hand";

/// The most pages of one run's jobs a plan reads.
const MOST_PAGES: usize = 10;

/// What GitLab names a pipeline and a job that failed.
pub(super) const GITLAB_FAILED: &str = "failed";

/// What GitHub names a workflow run that failed.
const GITHUB_FAILED: &str = "failure";

impl Opened<'_> {
    /// The failed runs on `head` that ran the check `check`, the newest
    /// `most` read, each with its failed job of that name and the exact
    /// call re-running that job alone, asked through `http`: GitHub
    /// Actions' runs and GitLab's pipelines whose job of that name failed,
    /// and nothing on Forgejo, which says why.
    ///
    /// # Errors
    ///
    /// Where the runs could not be asked or read.
    pub async fn planned(
        &self,
        http: &(dyn DynHttp + '_),
        failed: (&str, &str),
        most: usize,
    ) -> Result<Plan, Unpolled> {
        planned((self.origin, self.token), http, failed, most).await
    }
}

/// The failed runs of `origin` on `head` that ran the check `check`, read
/// with `token`, the newest `most` read, each with its failed job of that
/// name and the exact call re-running that job alone, asked through
/// `http`: GitHub Actions' runs and GitLab's pipelines whose job of that
/// name failed, and nothing on Forgejo, which says why.
///
/// # Errors
///
/// Where the runs could not be asked or read.
pub(crate) async fn planned(
    (origin, token): (&Origin, Option<&Token>),
    http: &(dyn DynHttp + '_),
    (head, check): (&str, &str),
    most: usize,
) -> Result<Plan, Unpolled> {
    let forge = origin.forge();
    let (runs, jobs, status) = match forge {
        Forge::Forgejo => return Ok(Plan::Unplanned(UNRERUN)),
        Forge::GitLab => (PIPELINES, FAILED_JOBS, GITLAB_FAILED),
        Forge::GitHub => (RUNS, JOBS, GITHUB_FAILED),
    };
    origin.checked()?;
    let limits = Limits::new().answer(origin.reading().parse);
    let newest = RunQuery::new().status(status).head_sha(head);
    let asked = origin
        .within(token, limits.page(most).items(most).pages(1))
        .and_then(|repository| repository.runs(&newest));
    let listed = found(http, runs, asked).await?;
    let rerun = |job: &Job| {
        let (api, path, id) = (origin.api(), origin.path(), job.id());
        match forge {
            Forge::GitLab => format!("POST {}/jobs/{id}/retry", crate::gitlab::project(api, path)),
            Forge::GitHub | Forge::Forgejo => {
                format!("POST {api}/repos/{path}/actions/jobs/{id}/rerun")
            }
        }
    };
    let fails = |job: &Job| match forge {
        Forge::GitLab => job.said() == GITLAB_FAILED,
        Forge::GitHub | Forge::Forgejo => failed(job.said()),
    };
    let mut planned = Vec::new();
    for run in listed.items() {
        let asked = origin
            .within(token, limits.page(PAGE).pages(MOST_PAGES))
            .and_then(|repository| repository.jobs(run.id(), &JobQuery::new().failed()));
        let ran = found(http, jobs, asked).await?;
        if let Some(job) = ran
            .items()
            .iter()
            .find(|job| job.name() == check && fails(job))
        {
            planned.push(Rerun {
                run: run.id().to_string(),
                job: job.id().to_string(),
                page: run.url().unwrap_or_default().to_owned(),
                call: rerun(job),
            });
        }
    }
    Ok(match (planned.is_empty(), forge) {
        (false, _) => Plan::Runs(planned),
        (true, Forge::GitLab) => Plan::Unplanned(NO_PIPELINE),
        (true, Forge::GitHub | Forge::Forgejo) => Plan::Unplanned(NO_RUN),
    })
}

#[cfg(test)]
mod tests;
