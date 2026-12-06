//! GitHub's deployments and their statuses, by webhook or a workflow's own
//! event.

use herald_wire::SourceError;
use jiff::Timestamp;
use serde::Deserialize;

use super::{DeploymentState, ForgeDeployment};
use crate::forge::Repository;
use crate::github::Account;
use crate::wire::read;

/// The name of GitHub's event of a deployment made.
const MADE: &str = "deployment";
/// The name of GitHub's event of a deployment's new status.
const STATUS: &str = "deployment_status";
/// The environment GitHub takes as production where a deployment names no
/// `production_environment`, as its API's own default.
pub(super) const PRODUCTION_ENVIRONMENT: &str = "production";

/// Whether the event `name` is one of GitHub's of a deployment.
pub(super) fn hooked(name: &str) -> bool {
    name == MADE || name == STATUS
}

/// A deployment, as GitHub's events describe it.
#[derive(Deserialize)]
struct Deployment {
    id: u64,
    sha: Option<String>,
    #[serde(rename = "ref")]
    reference: Option<String>,
    task: Option<String>,
    environment: String,
    description: Option<String>,
    creator: Option<Account>,
    created_at: Timestamp,
    production_environment: Option<bool>,
}

/// A deployment's status, as GitHub's `deployment_status` event describes
/// it.
#[derive(Deserialize)]
struct Status {
    state: String,
    description: Option<String>,
    environment_url: Option<String>,
    log_url: Option<String>,
    target_url: Option<String>,
    created_at: Timestamp,
    updated_at: Option<Timestamp>,
}

/// A repository, as GitHub's events name it.
#[derive(Deserialize)]
struct Named {
    id: u64,
    name: String,
    full_name: String,
    html_url: Option<String>,
}

/// GitHub's `deployment` or `deployment_status` event.
#[derive(Deserialize)]
struct Hooked {
    deployment: Deployment,
    deployment_status: Option<Status>,
    repository: Named,
}

/// `text`, where it holds something.
fn given(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.is_empty())
}

/// Whether a deployment to `environment`, flagged `flag` where GitHub
/// names one, is to production.
pub(super) fn production(flag: Option<bool>, environment: &str) -> bool {
    flag.unwrap_or(environment == PRODUCTION_ENVIRONMENT)
}

/// What GitHub's deployment event of the name `name`, `payload`, names:
/// the repository's full path, the repository, and the deployment in the
/// state it reached: its status's, or `pending` for a deployment made with
/// none; nothing where GitHub names a state herald does not read.
pub(super) fn delivered(
    name: &str,
    payload: &[u8],
) -> Result<(String, Repository, Option<ForgeDeployment>), SourceError> {
    let what = super::HOOKED.github;
    let hooked: Hooked = read(what, payload)?;
    let deployment = hooked.deployment;
    let status = hooked.deployment_status.filter(|_| name == STATUS);
    let state = match &status {
        Some(status) => DeploymentState::github(&status.state),
        None => Some(DeploymentState::Pending),
    };
    let repository = hooked.repository;
    let read = state.map(|state| {
        let (description, environment_url, log_url, occurred) = match status {
            Some(status) => (
                given(status.description).or_else(|| given(deployment.description.clone())),
                status.environment_url,
                given(status.log_url).or(status.target_url),
                status.updated_at.unwrap_or(status.created_at),
            ),
            None => (
                given(deployment.description.clone()),
                None,
                None,
                deployment.created_at,
            ),
        };
        let environment = deployment.environment;
        ForgeDeployment {
            id: deployment.id,
            production: production(deployment.production_environment, &environment),
            environment,
            state,
            tier: None,
            reference: given(deployment.reference),
            commit: given(deployment.sha),
            task: given(deployment.task),
            creator: deployment.creator.map(|creator| creator.login),
            description,
            environment_url,
            log_url,
            occurred,
        }
    });
    Ok((
        repository.full_name,
        Repository {
            id: repository.id,
            name: repository.name,
            page: repository.html_url,
        },
        read,
    ))
}
