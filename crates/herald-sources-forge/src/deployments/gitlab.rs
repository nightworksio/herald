//! GitLab's deployments, by its Deployment Hook.

use herald_wire::SourceError;
use jiff::Timestamp;
use serde::Deserialize;

use super::{DeploymentState, ForgeDeployment};
use crate::forge::Repository;
use crate::wire::read;

/// The name GitLab gives its deployment webhook's deliveries.
pub(super) const HOOK: &str = "Deployment Hook";
/// The tier of a GitLab environment herald reads as production.
pub(super) const PRODUCTION_TIER: &str = "production";

/// A project, as GitLab's webhook names it.
#[derive(Deserialize)]
struct Project {
    id: u64,
    path_with_namespace: String,
    web_url: Option<String>,
}

/// Who acted, as GitLab's webhook names them.
#[derive(Deserialize)]
struct User {
    username: String,
}

/// GitLab's deployment event.
#[derive(Deserialize)]
struct Hooked {
    status: String,
    #[serde(default, deserialize_with = "crate::gitlab::when")]
    status_changed_at: Option<Timestamp>,
    deployment_id: u64,
    deployable_url: Option<String>,
    environment: String,
    environment_tier: Option<String>,
    environment_external_url: Option<String>,
    project: Project,
    short_sha: Option<String>,
    user: Option<User>,
    commit_title: Option<String>,
}

/// Whether a deployment to an environment of `tier`, where GitLab names
/// one, is to production.
pub(super) fn production(tier: Option<&str>) -> bool {
    tier == Some(PRODUCTION_TIER)
}

/// What GitLab's deployment event `payload` names: the project's full
/// path, the project, and the deployment in the state it reached; nothing
/// where GitLab names a status herald does not read. GitLab's hook names
/// no reference, so the deployment carries none, nor a version.
pub(super) fn delivered(
    payload: &[u8],
) -> Result<(String, Repository, Option<ForgeDeployment>), SourceError> {
    let what = super::HOOKED.gitlab;
    let hooked: Hooked = read(what, payload)?;
    let occurred = hooked.status_changed_at.ok_or(SourceError::Unreadable {
        what,
        reason: "the deployment names no time its status changed".to_owned(),
    })?;
    let project = hooked.project;
    let repository = Repository {
        id: project.id,
        name: project
            .path_with_namespace
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned(),
        page: project.web_url,
    };
    let deployment = DeploymentState::gitlab(&hooked.status).map(|state| ForgeDeployment {
        id: hooked.deployment_id,
        production: production(hooked.environment_tier.as_deref()),
        environment: hooked.environment,
        state,
        tier: hooked.environment_tier,
        reference: None,
        commit: hooked.short_sha,
        task: None,
        creator: hooked.user.map(|user| user.username),
        description: hooked.commit_title,
        environment_url: hooked.environment_external_url,
        log_url: hooked.deployable_url,
        occurred,
    });
    Ok((project.path_with_namespace, repository, deployment))
}
