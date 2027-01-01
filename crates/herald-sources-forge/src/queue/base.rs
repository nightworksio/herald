//! A release's base branch read: its head's combined check state, each
//! request asked on the validators kept from the last read (ADR-0083).

use herald_core::{
    BaseRead, Checks, KeptBase, KeptCheck, Validators, joined_checks, status, unreserved,
};
use herald_kinds::{BaseFound, Unpolled};
use herald_ports::{Answered as _, Answering as _};
use lunarlight_forge::{CheckValidators, Job, JobQuery, Listed, Rechecked};
use lunarlight_http::DynHttp;
use serde::Deserialize;

use super::detail::{self, CHECKS};
use super::gitlab::PIPELINE;
use super::rerun::GITLAB_FAILED;
use super::{PAGE, failed};
use crate::asked::{allowed, found};
use crate::forge::validators;
use crate::limited::{checked, limited};
use crate::paging::REFUSED;
use crate::queue::capacity::UNSEEN;
use crate::{Forge, Origin, Token};

/// What a base branch's head's checks are read as.
const BASE: &str = "a base branch's checks";

/// What a GitLab base branch's failed jobs are read as.
const FAILED_JOBS: &str = "a base branch's failed jobs";

/// Why a GitHub base branch's checks could not be read where it refused.
pub const GITHUB_REFUSED: &str = "the token may not read its base branch's checks: a GitHub App or fine-grained token needs Checks: read and Commit statuses: read, a classic token repo (public_repo for a public repository)";

/// Why a GitLab base branch's pipeline could not be read where it refused.
pub const GITLAB_REFUSED: &str = "the token may not read its base branch's pipeline: it needs read_api and the Reporter role or higher";

/// Why a Forgejo base branch's statuses could not be read where it
/// refused.
pub const FORGEJO_REFUSED: &str = "the token may not read its base branch's statuses: it needs read access to the repository's code";

/// The GitLab pipeline states that end in failure.
pub(crate) const PIPELINE_FAILED: [&str; 2] = ["failed", "canceled"];

/// The GitLab pipeline states that end with nothing failed.
pub(crate) const PIPELINE_PASSED: [&str; 2] = ["success", "skipped"];

#[derive(Deserialize)]
struct Pipeline {
    id: u64,
    status: String,
}

#[derive(Deserialize)]
struct Combined {
    #[serde(default)]
    statuses: Vec<Status>,
}

#[derive(Deserialize)]
struct Status {
    context: String,
    state: String,
}

/// What a branch whose read was refused for `reason` is found as.
fn unread(reason: &str) -> BaseFound {
    BaseFound {
        read: BaseRead::Unread(reason.to_owned()),
        parts: Vec::new(),
    }
}

/// Why `forge` refused a read with `status`, one of [`REFUSED`].
const fn refused(forge: Forge, status: u16) -> &'static str {
    match (forge, status) {
        (_, status::NOT_FOUND) => UNSEEN,
        (Forge::GitHub, _) => GITHUB_REFUSED,
        (Forge::GitLab, _) => GITLAB_REFUSED,
        (Forge::Forgejo, _) => FORGEJO_REFUSED,
    }
}

/// What GitHub's combined status `body` says, parsing no more than
/// `parse` bytes.
fn statuses(body: &[u8], parse: usize) -> Result<Checks, herald_wire::SourceError> {
    let combined: Combined = herald_wire::read(CHECKS, parse, body)?;
    Ok(detail::fold(combined.statuses.into_iter().map(|status| {
        let ran = status.state != detail::RUNNING;
        let failed = failed(&status.state);
        (status.context, ran, failed)
    })))
}

/// The names of the jobs that failed the GitLab pipeline `pipeline` of the
/// project at `origin`, read with `token` through `http`: those that may
/// fail left out, and the pipeline named where no other is.
async fn failures(
    http: &(dyn DynHttp + '_),
    (origin, token): (&Origin, Option<&Token>),
    pipeline: u64,
) -> Result<Vec<String>, Unpolled> {
    let repository = origin.paged(token, PAGE)?;
    let asked = repository.jobs(pipeline, &JobQuery::new().failed());
    let jobs: Listed<Job> = found(http, FAILED_JOBS, asked).await?;
    let mut names: Vec<String> = jobs
        .items()
        .iter()
        .filter(|job| job.said() == GITLAB_FAILED && !job.allowed_to_fail())
        .map(|job| job.name().to_owned())
        .collect();
    if names.is_empty() {
        names.push(PIPELINE.to_owned());
    }
    Ok(names)
}

/// What the newest pipeline GitLab's listing `body` holds says, its failed
/// jobs read by one more request where it failed.
async fn pipeline(
    http: &(dyn DynHttp + '_),
    (origin, token): (&Origin, Option<&Token>),
    body: &[u8],
) -> Result<Checks, Unpolled> {
    let parse = origin.reading().parse;
    let listed: Vec<Pipeline> =
        herald_wire::read(BASE, parse, body).map_err(Unpolled::unreadable)?;
    let Some(pipeline) = listed.into_iter().next() else {
        return Ok(Checks::Absent);
    };
    let status = pipeline.status.as_str();
    if PIPELINE_PASSED.contains(&status) {
        return Ok(Checks::Passed);
    }
    if !PIPELINE_FAILED.contains(&status) {
        return Ok(Checks::Pending);
    }
    let names = failures(http, (origin, token), pipeline.id).await?;
    Ok(Checks::Failed(names))
}

/// The combined status of `branch`'s head on Forgejo, as [`based`] reads
/// one, asked on the validators of `kept` where there is one.
async fn combined(
    http: &(dyn DynHttp + '_),
    (origin, token): (&Origin, Option<&Token>),
    branch: &str,
    kept: Option<&KeptCheck>,
) -> Result<BaseFound, Unpolled> {
    let known = kept.map(|part| {
        let Validators {
            etag,
            last_modified,
        } = &part.validators;
        lunarlight_http::Validators::given(etag.as_deref(), last_modified.as_deref())
    });
    let known = CheckValidators::new(Vec::new(), known.into_iter().collect());
    let asked = origin
        .paged(token, PAGE)?
        .checks(branch)
        .and_then(|checks| checks.relisted(known));
    let rechecked = match allowed(http, BASE, asked).await? {
        Ok(rechecked) => rechecked,
        Err(status) => {
            return Ok(unread(refused(Forge::Forgejo, status)));
        }
    };
    let part = match rechecked {
        Rechecked::Unchanged => kept.cloned(),
        Rechecked::Listed { listed, validators } => Some(KeptCheck {
            validators: validators
                .statuses()
                .first()
                .map(herald_wire::kept)
                .unwrap_or_default(),
            checks: detail::statuses(listed.items()),
        }),
    };
    Ok(checked_as(part.into_iter().collect()))
}

/// What a branch whose requests came to `parts` is found as.
fn checked_as(parts: Vec<KeptCheck>) -> BaseFound {
    BaseFound {
        read: BaseRead::Checked(joined_checks(parts.iter().map(|part| part.checks.clone()))),
        parts,
    }
}

/// The combined check state of `branch`'s head in the repository at
/// `origin`, read with `token` through `http`, each request conditional on
/// `kept`'s validators where it fits, an unchanged answer read as kept;
/// the branch named unread with why where the forge refused.
///
/// # Errors
///
/// Where a request could not be asked, the forge's rate limit was reached,
/// or it answered what is no check state.
pub(crate) async fn based(
    http: &(dyn DynHttp + '_),
    (origin, token): (&Origin, Option<&Token>),
    branch: &str,
    kept: Option<&KeptBase>,
) -> Result<BaseFound, Unpolled> {
    let forge = origin.forge();
    let name = unreserved(branch);
    let paths = match forge {
        Forge::Forgejo => {
            let kept = kept.and_then(|kept| kept.fitting(1)?.first());
            return combined(http, (origin, token), branch, kept).await;
        }
        Forge::GitHub => vec![
            detail::runs_path(&name),
            format!("/commits/{name}/status?per_page={PAGE}"),
        ],
        Forge::GitLab => vec![format!("/pipelines?ref={name}&per_page=1")],
    };
    let kept = kept.and_then(|kept| kept.fitting(paths.len()));
    let mut parts = Vec::with_capacity(paths.len());
    for (index, path) in paths.iter().enumerate() {
        let before = kept.and_then(|kept| kept.get(index));
        let asked = origin.get(path, token)?.conditional(
            before.and_then(|part| part.validators.etag.as_deref()),
            before.and_then(|part| part.validators.last_modified.as_deref()),
        );
        let answer = http.answer(asked).await.map_err(Unpolled::unreachable)?;
        if let Some(limited) = limited(forge, BASE, &answer) {
            return Err(limited);
        }
        if REFUSED.contains(&answer.status) {
            return Ok(unread(refused(forge, answer.status)));
        }
        if let Some(part) = before.filter(|_| Forge::unchanged(&answer)) {
            parts.push(part.clone());
            continue;
        }
        checked(forge, BASE, &answer)?;
        let (body, parse) = (answer.whole(), origin.reading().parse);
        let checks = match (forge, index) {
            (Forge::GitLab, _) => pipeline(http, (origin, token), body).await?,
            (_, 0) => detail::runs(body, parse).map_err(Unpolled::unreadable)?,
            _ => statuses(body, parse).map_err(Unpolled::unreadable)?,
        };
        parts.push(KeptCheck {
            validators: validators(&answer),
            checks,
        });
    }
    Ok(checked_as(parts))
}

#[cfg(test)]
mod tests;
