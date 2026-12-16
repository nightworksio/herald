//! The release a forge's CI run announces: read from the run's event file,
//! or asked of the forge by its tag.

use std::collections::BTreeMap;

use herald_compose::GITHUB_TOKEN;
use herald_core::{Event, PrereleaseRule, Signal};
use herald_environment::EnvSecrets;
use herald_kinds::{GITHUB_REPOSITORY, Unpolled};
use herald_ports::Answering as _;
use herald_sources_forge::{
    Forge, Origin, Repository, Signals, SourceOptions, Token, tag_event_of,
};
use lunarlight_ci::{Job, Variables};
use lunarlight_secret::Secrets;

use super::output::Logged;
use super::{Connect, JOB_TOKEN};

/// A forge's CI: the variables it names a run's repository and token in,
/// and how its job is read.
pub(super) struct Ci {
    /// The repository's path.
    pub(super) repository: &'static str,
    /// The CI whose variables say the rest of the run.
    pub(super) runs: lunarlight_ci::Ci,
    /// The run's own token.
    token: &'static str,
}

impl Ci {
    pub(super) const fn of(forge: Forge) -> Self {
        match forge {
            Forge::GitHub => Self {
                repository: GITHUB_REPOSITORY,
                runs: lunarlight_ci::Ci::GithubActions,
                token: GITHUB_TOKEN,
            },
            Forge::Forgejo => Self {
                repository: GITHUB_REPOSITORY,
                runs: lunarlight_ci::Ci::ForgejoActions,
                token: GITHUB_TOKEN,
            },
            Forge::GitLab => Self {
                repository: herald_wire::gitlab::CI_PROJECT_PATH,
                runs: lunarlight_ci::Ci::GitlabCi,
                token: JOB_TOKEN,
            },
        }
    }

    /// What `vars` say of the run, read as this CI writes them.
    pub(super) fn job(&self, vars: &BTreeMap<String, String>) -> Job {
        Job::of(self.runs, &vars.iter().collect())
    }
}

pub(super) fn variable(vars: &BTreeMap<String, String>, name: &str) -> Result<String, String> {
    vars.iter()
        .collect::<Variables<'_>>()
        .required(name)
        .map(str::to_owned)
        .map_err(|unset| format!("{unset}; herald reads it from the CI run"))
}

/// The tag a GitHub Actions run pushing one is for, where it is.
pub(super) fn pushed(vars: &BTreeMap<String, String>) -> Option<String> {
    let job = Job::of(lunarlight_ci::Ci::GithubActions, &vars.iter().collect());
    job.tag()
        .filter(|tag| job.event_name() == Some("push") && !tag.is_empty())
        .map(str::to_owned)
}

/// The run's own event file, which GitHub Actions names.
pub(super) fn event_file(vars: &BTreeMap<String, String>) -> Result<Vec<u8>, String> {
    let path = variable(vars, "GITHUB_EVENT_PATH")?;
    std::fs::read(&path).map_err(|error| format!("{path} could not be read: {error}"))
}

/// The release the run's own event publishes, if it does.
pub(super) fn evented(
    (forge, rule): (Forge, PrereleaseRule),
    vars: &BTreeMap<String, String>,
    out: &mut Logged<'_>,
) -> Result<Option<Event>, String> {
    let event_name = variable(vars, "GITHUB_EVENT_NAME")?;
    if event_name != "release" {
        out.info(format!(
            "The run's event is {event_name}, not a release; nothing to announce."
        ));
        return Ok(None);
    }
    let payload = event_file(vars)?;
    let event = forge
        .event(&payload, rule)
        .map_err(|error| error.to_string())?;
    if event.is_none() {
        out.info("The release is not published, or is a draft; nothing to announce.");
    }
    Ok(event)
}

/// The GitLab CI pipeline's project, as its variables name it.
pub(super) fn project(vars: &BTreeMap<String, String>) -> Result<Repository, String> {
    let id = variable(vars, "CI_PROJECT_ID")?;
    Ok(Repository {
        id: id
            .parse()
            .map_err(|_| format!("CI_PROJECT_ID is {id}, not a project's id"))?,
        name: variable(vars, "CI_PROJECT_NAME")?,
        page: variable(vars, "CI_PROJECT_URL").ok(),
    })
}

/// The release tagged `tag` of the repository `options` names on `forge`,
/// asked for with the source's token, or else the run's own; the
/// repository asked for too where the run does not name it.
pub(super) async fn tagged(
    options: &SourceOptions,
    (forge, signals): (Forge, &Signals),
    tag: &str,
    known: Option<Repository>,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut Logged<'_>,
) -> Result<Option<Event>, String> {
    let secrets = EnvSecrets::from_vars(vars.clone());
    let token = match &options.token {
        Some(named) => {
            Some(Token::Named(secrets.get(&named.secret).await.map_err(
                |_| format!("{} is not set; the source names it", named.secret),
            )?))
        }
        None => secrets.get(Ci::of(forge).token).await.ok().map(Token::Run),
    };
    let origin = Origin::new(
        forge,
        options,
        options.repository.as_deref().unwrap_or_default(),
    );
    let http = connect.reach(origin.api())?;
    let rule = signals.prerelease;
    let token = token.as_ref();
    let tag_event = || async {
        tag_event_of(&origin, &http, (tag, token), rule)
            .await
            .map(Some)
            .map_err(Unpolled::into_reason)
    };
    if !signals.takes(Signal::Release) {
        return tag_event().await;
    }
    let asked = |request| async {
        http.answer(request)
            .await
            .map_err(|error| error.to_string())
    };
    let said = Unpolled::into_reason;
    let request = origin.release_request(tag, token).map_err(said)?;
    let answer = asked(request).await?;
    if answer.status == herald_core::status::NOT_FOUND && signals.takes(Signal::Tag) {
        return tag_event().await;
    }
    let repository = if let Some(repository) = known {
        repository
    } else {
        let described = asked(origin.repository_request(token).map_err(said)?).await?;
        forge
            .repository(&described)
            .map_err(|error| error.to_string())?
    };
    let event = forge
        .release(&repository, &answer, rule)
        .map_err(|error| error.to_string())?;
    if event.is_none() {
        out.info(format!(
            "The release {tag} is a draft; nothing to announce."
        ));
    }
    Ok(event)
}
