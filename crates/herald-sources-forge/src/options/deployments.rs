//! The keys that choose a forge source's deployments (ADR-0113).

use herald_core::{Glob, Signal};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{SourceOptions, globs};
use crate::Forge;

/// The state a deployment reached, in GitHub's words where GitHub has one,
/// which every forge's deployment is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentState {
    /// It waits to start: GitLab's `created`.
    Queued,
    /// It is pending: GitHub's `pending`, and a deployment made with no
    /// status yet.
    Pending,
    /// It waits for an approval or a manual action: GitLab's `blocked`.
    Waiting,
    /// It runs: GitLab's `running`.
    InProgress,
    /// It deployed.
    Success,
    /// It failed: GitLab's `failed`.
    Failure,
    /// It could not run.
    Error,
    /// A newer deployment to its environment took its place.
    Inactive,
    /// It was cancelled: GitLab's `canceled`.
    Cancelled,
    /// It was skipped, on GitLab.
    Skipped,
    /// Someone approved it, on GitLab Premium and Ultimate.
    Approved,
    /// Someone rejected it, on GitLab Premium and Ultimate.
    Rejected,
}

impl DeploymentState {
    /// Every state.
    pub const ALL: [Self; 12] = [
        Self::Queued,
        Self::Pending,
        Self::Waiting,
        Self::InProgress,
        Self::Success,
        Self::Failure,
        Self::Error,
        Self::Inactive,
        Self::Cancelled,
        Self::Skipped,
        Self::Approved,
        Self::Rejected,
    ];

    /// Its name, as `deployments.states` writes it and a deployment's
    /// `state` attribute holds it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Pending => "pending",
            Self::Waiting => "waiting",
            Self::InProgress => "in_progress",
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Error => "error",
            Self::Inactive => "inactive",
            Self::Cancelled => "cancelled",
            Self::Skipped => "skipped",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }

    /// Whether a deployment in it is over: it deployed, failed, could not
    /// run, was cancelled or was skipped.
    #[must_use]
    pub fn last(self) -> bool {
        DEPLOYMENT_STATES.contains(&self)
    }

    /// The state GitHub names `name`, in any case, where it names one.
    pub(crate) fn github(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|state| state.name() == name && !state.gitlab_only())
    }

    /// The state GitLab names `name`, where it names one.
    pub(crate) fn gitlab(name: &str) -> Option<Self> {
        Some(match name {
            "created" => Self::Queued,
            "blocked" => Self::Waiting,
            "running" => Self::InProgress,
            "success" => Self::Success,
            "failed" => Self::Failure,
            "canceled" => Self::Cancelled,
            "skipped" => Self::Skipped,
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            _ => return None,
        })
    }

    /// Whether only GitLab reports it.
    const fn gitlab_only(self) -> bool {
        matches!(
            self,
            Self::Cancelled | Self::Skipped | Self::Approved | Self::Rejected
        )
    }
}

/// How a deployment is announced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DeploymentAnnounce {
    /// Once for each state it ends in, each a post of its own.
    #[default]
    Final,
    /// As one post, edited to each state it reaches, where the destination
    /// edits.
    Each,
}

/// Which deployments a source announces, where its signals take
/// "deployment".
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Deployments {
    /// The environments, as globs as `include` writes them, one of which a
    /// deployment announced went to; every environment where empty.
    #[serde(default)]
    pub environments: Vec<String>,
    /// The states a deployment is announced in: `queued`, `pending`,
    /// `waiting`, `in_progress`, `success`, `failure`, `error`,
    /// `inactive`, and GitLab's `cancelled`, `skipped`, `approved` and
    /// `rejected`; where absent, the states a deployment ends in
    /// (`success`, `failure`, `error`, `cancelled`, `skipped`) under
    /// `announce = "final"`, and every state under `announce = "each"`.
    pub states: Option<Vec<DeploymentState>>,
    /// Whether only deployments to a production environment are announced
    /// (true), or only the others (false); both where absent. GitHub's
    /// `production_environment` says which, and where it is absent the
    /// environment named `production` is, as GitHub's own default; a
    /// GitLab environment is where its tier is `production`.
    pub production: Option<bool>,
    /// How a deployment is announced: once for each state it ends in
    /// ("final"), or as one post edited to each state it reaches, as an
    /// edited Release's is ("each"), where the destination edits; "final"
    /// where absent.
    pub announce: Option<DeploymentAnnounce>,
}

/// The states a deployment is announced in where `deployments.states` is
/// absent under `announce = "final"`: those it ends in.
pub const DEPLOYMENT_STATES: [DeploymentState; 5] = [
    DeploymentState::Success,
    DeploymentState::Failure,
    DeploymentState::Error,
    DeploymentState::Cancelled,
    DeploymentState::Skipped,
];

/// Why a Forgejo or Gitea source refuses the `deployment` signal.
pub const FORGEJO_UNDEPLOYED: &str = "signals takes \"deployment\", which Forgejo and Gitea record none of: their API names no deployment (Codeberg's Forgejo API 17.0.0 has no deployments path); remove it, and announce a deployment through an app's event of kind \"deployment\", which herald:deployment renders as a forge's (.docs/deployments.md)";

/// Which deployments a source announces, read from its `deployments`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeploymentChoice {
    pub(crate) environments: Vec<Glob>,
    pub(crate) states: Vec<DeploymentState>,
    pub(crate) production: Option<bool>,
    pub(crate) announce: DeploymentAnnounce,
}

impl DeploymentChoice {
    /// Whether it announces a deployment to `environment`, a production
    /// one where `production` says so, in `state`.
    pub(crate) fn takes(
        &self,
        environment: &str,
        production: bool,
        state: DeploymentState,
    ) -> bool {
        self.states.contains(&state)
            && self.production.is_none_or(|wanted| wanted == production)
            && (self.environments.is_empty()
                || self
                    .environments
                    .iter()
                    .any(|glob| glob.matches(environment)))
    }
}

impl SourceOptions {
    /// Which deployments the source announces.
    pub(crate) fn deployment_choice(&self) -> DeploymentChoice {
        let deployments = self.deployments.clone().unwrap_or_default();
        let announce = deployments.announce.unwrap_or_default();
        DeploymentChoice {
            environments: globs(&deployments.environments).unwrap_or_default(),
            states: deployments.states.unwrap_or_else(|| match announce {
                DeploymentAnnounce::Final => DEPLOYMENT_STATES.to_vec(),
                DeploymentAnnounce::Each => DeploymentState::ALL.to_vec(),
            }),
            production: deployments.production,
            announce,
        }
    }

    /// Whether the `deployment` signal and `deployments` are sound on
    /// `forge`: Forgejo records no deployment, and `deployments` is given
    /// only where some repository the source takes announces them.
    pub(super) fn deployments_check(&self, forge: Forge) -> Result<(), String> {
        if forge == Forge::Forgejo && self.may_take(Signal::Deployment) {
            return Err(FORGEJO_UNDEPLOYED.to_owned());
        }
        let Some(deployments) = &self.deployments else {
            return Ok(());
        };
        if !self.may_take(Signal::Deployment) {
            return Err(
                "deployments chooses deployments, which no repository the source takes announces; add \"deployment\" to signals, or remove deployments".to_owned(),
            );
        }
        if deployments.states.as_ref().is_some_and(Vec::is_empty) {
            return Err(
                "deployments.states names nothing, so no deployment would be announced; name one, or remove deployments.states".to_owned(),
            );
        }
        let unending = deployments
            .states
            .iter()
            .flatten()
            .find(|state| !state.last());
        if let (DeploymentAnnounce::Final, Some(state)) =
            (deployments.announce.unwrap_or_default(), unending)
        {
            return Err(format!(
                "deployments.states names {}, which no deployment ends in, and announce = \"final\" announces only the states one ends in; give announce = \"each\", or remove it",
                state.name()
            ));
        }
        globs(&deployments.environments)
            .map_err(|error| format!("deployments.environments: {error}"))?;
        Ok(())
    }
}
