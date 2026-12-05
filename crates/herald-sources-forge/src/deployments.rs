//! A repository's deployments, each announced as the `deployment` signal
//! in the state it reached: GitHub's deployments and their statuses, and
//! GitLab's deployments (ADR-0113).

use std::collections::BTreeMap;

use herald_core::{
    Attribute, COMMIT, CREATOR, Draft, ENVIRONMENT, Event, ID, Kind, LOG_LINK, PRODUCTION, REF,
    SIGNAL, STATE, Signal, TASK, TIER, VERSION, version_named, web_url,
};
use herald_wire::SourceError;
use jiff::Timestamp;

use crate::Forge;
use crate::forge::Repository;
use crate::listing::Named;
use crate::milestones::DESCRIPTION_MOST;
use crate::options::{DeploymentAnnounce, DeploymentChoice, DeploymentState};

mod github;
mod gitlab;

/// A deployment in the state it reached, as herald reads it from any forge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgeDeployment {
    pub(crate) id: u64,
    pub(crate) environment: String,
    pub(crate) state: DeploymentState,
    pub(crate) production: bool,
    pub(crate) tier: Option<String>,
    pub(crate) reference: Option<String>,
    pub(crate) commit: Option<String>,
    pub(crate) task: Option<String>,
    pub(crate) creator: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) environment_url: Option<String>,
    pub(crate) log_url: Option<String>,
    pub(crate) occurred: Timestamp,
}

/// What a deployment's title says of the state it reached.
const fn reached(state: DeploymentState) -> &'static str {
    match state {
        DeploymentState::Queued => "is queued",
        DeploymentState::Pending => "is pending",
        DeploymentState::Waiting => "waits for approval",
        DeploymentState::InProgress => "started",
        DeploymentState::Success => "succeeded",
        DeploymentState::Failure => "failed",
        DeploymentState::Error => "could not run",
        DeploymentState::Inactive => "was replaced",
        DeploymentState::Cancelled => "was cancelled",
        DeploymentState::Skipped => "was skipped",
        DeploymentState::Approved => "was approved",
        DeploymentState::Rejected => "was rejected",
    }
}

/// `url`, where it is a web address.
fn linked(url: Option<String>) -> Option<String> {
    url.filter(|url| web_url(url))
}

impl ForgeDeployment {
    /// Whether `choice` announces it.
    pub(crate) fn chosen(&self, choice: &DeploymentChoice) -> bool {
        choice.takes(&self.environment, self.production, self.state)
    }

    /// The event it makes as a deployment of `repository`, read as `what`,
    /// named on the host of the repository's page: one of its own for each
    /// state where `announce` is "final", one for the deployment where it
    /// is "each", so each state edits its post.
    pub(crate) fn event(
        self,
        what: &'static str,
        repository: &Repository,
        announce: DeploymentAnnounce,
    ) -> Result<Event, SourceError> {
        let host = crate::wire::host_named(what, repository, "")?;
        let identity = match announce {
            DeploymentAnnounce::Final => format!(
                "{host}/{}/deployment/{}/{}",
                repository.id,
                self.id,
                self.state.name()
            ),
            DeploymentAnnounce::Each => {
                format!("{host}/{}/deployment/{}", repository.id, self.id)
            }
        };
        let of = self
            .reference
            .as_deref()
            .map_or_else(String::new, |reference| format!(" of {reference}"));
        let title = format!(
            "Deployment{of} to {} {}",
            self.environment,
            reached(self.state)
        );
        let mut body = self.description.unwrap_or_default();
        body.truncate(body.floor_char_boundary(DESCRIPTION_MOST));
        let text = |value: &str| Attribute::Text(value.to_owned());
        let version = self
            .reference
            .as_deref()
            .filter(|reference| version_named(reference))
            .map(ToOwned::to_owned);
        let mut attributes = BTreeMap::from([
            (SIGNAL.to_owned(), text(Signal::Deployment.name())),
            (ENVIRONMENT.to_owned(), text(&self.environment)),
            (STATE.to_owned(), text(self.state.name())),
            (PRODUCTION.to_owned(), Attribute::Flag(self.production)),
            (ID.to_owned(), Attribute::Number(self.id.into())),
        ]);
        for (name, value) in [
            (TIER, self.tier),
            (REF, self.reference),
            (COMMIT, self.commit),
            (TASK, self.task),
            (CREATOR, self.creator),
            (VERSION, version),
        ] {
            if let Some(value) = value {
                attributes.insert(name.to_owned(), Attribute::Text(value));
            }
        }
        let links = [
            (ENVIRONMENT, linked(self.environment_url)),
            (LOG_LINK, linked(self.log_url)),
        ]
        .into_iter()
        .filter_map(|(name, url)| url.map(|url| (name.to_owned(), url)))
        .collect();
        let draft = Draft {
            identity,
            kind: Kind::DEPLOYMENT,
            project: repository.name.clone(),
            title,
            body,
            links,
            attributes,
            occurred: self.occurred,
        };
        Event::normalise(draft).map_err(|problem| SourceError::Invalid { what, problem })
    }
}

/// What a deployment's webhook delivery is read as on each forge.
pub(crate) const HOOKED: Named = Named {
    github: "GitHub's deployment event",
    gitlab: "GitLab's deployment hook",
    forgejo: "Forgejo's deployment event",
};

/// What a deployment's webhook delivery is read as on `forge`.
pub(crate) const fn hooked_what(forge: Forge) -> &'static str {
    HOOKED.on(forge)
}

/// Whether the event `name` on `forge` is of a deployment.
pub(crate) fn hooked(forge: Forge, name: &str) -> bool {
    match forge {
        Forge::GitHub => github::hooked(name),
        Forge::GitLab => name == gitlab::HOOK,
        Forge::Forgejo => false,
    }
}

/// Whether the event `name` on `forge` is of a deployment.
#[must_use]
pub fn of_a_deployment(forge: Forge, name: &str) -> bool {
    hooked(forge, name)
}

/// What a deployment's webhook delivery names: the repository's full
/// path, and the deployment's event where the source's choice announces
/// it.
#[derive(Debug)]
pub(crate) struct Delivered {
    pub(crate) path: String,
    pub(crate) event: Option<Event>,
}

/// What the deployment delivery `payload` on `forge`, of the event named
/// `name`, names, its event where `choice` announces it.
///
/// # Errors
///
/// When the payload is not the deployment event it is named, or its
/// deployment makes no event.
pub(crate) fn delivered(
    forge: Forge,
    (name, payload): (&str, &[u8]),
    choice: &DeploymentChoice,
) -> Result<Delivered, SourceError> {
    let what = hooked_what(forge);
    let (path, repository, deployment) = match forge {
        Forge::GitLab => gitlab::delivered(payload)?,
        Forge::GitHub | Forge::Forgejo => github::delivered(name, payload)?,
    };
    let event = deployment
        .filter(|deployment| deployment.chosen(choice))
        .map(|deployment| deployment.event(what, &repository, choice.announce))
        .transpose()?;
    Ok(Delivered { path, event })
}

/// What a CI run's own event of the name `name`, `payload`, announces for
/// a source of `options` on `forge`: the deployment's event, from its
/// repository, where it is of a deployment `deployments` chooses; nothing
/// otherwise.
///
/// # Errors
///
/// When the payload is not the deployment event it is named, or its
/// deployment makes no event.
pub fn ci_deployment(
    (forge, options): (Forge, &crate::SourceOptions),
    (name, payload): (&str, &[u8]),
) -> Result<Option<Event>, SourceError> {
    if !hooked(forge, name) {
        return Ok(None);
    }
    let found = delivered(forge, (name, payload), &options.deployment_choice())?;
    let Some(event) = found.event else {
        return Ok(None);
    };
    let delivered = crate::delivered::delivered(forge, hooked_what(forge), payload)?;
    let host = crate::forge::host_of(forge, &crate::forge::api_of(forge, options));
    Ok(Some(event.from_origin(crate::delivered::origin(
        forge, &host, delivered,
    ))))
}

#[cfg(test)]
mod tests;
