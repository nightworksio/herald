//! What starts herald where a first run writes a workflow (ADR-0091
//! decisions 3 and 5): its default read from the repository's workflows,
//! said with why, and asked; and what a first run prints for the
//! operator to add to the workflow that makes the release.

use std::path::Path;

use herald_sources_forge::Forge;

use super::made::{Detected, Making, detected};
use super::workflow::{Ci, FILE, Workflow, dispatching};
use super::written::Kept;
use crate::asking::{Asking, Question};

/// Why `--trigger schedule` is refused on the markers store.
const UNCURSORED: &str = "herald poll stops on the markers store, which keeps no cursors, so schedule announces nothing there; answer another trigger";

/// Why `--trigger release` and `--trigger job` are refused on the
/// actions-cache store.
const UNSAVED: &str = "the actions-cache store saves records only from a run on the default branch, and a run on a release or in the release's workflow is on its tag, so it saves nothing; answer dispatch, which starts herald.yml on the default branch, or schedule";

/// Why a first run on the actions-cache store runs herald on the default
/// branch.
const CACHED: &str = "the actions-cache store saves records only from a run on the default branch";

/// Where the release's workflow does not run on its tag's push.
const UNTAGGED: &str = "It names the release by github.ref_name, the tag a tag's push runs on; where that workflow runs on anything else, give the release's tag there.";

/// The job an announce job waits for where no step making the release is
/// read.
const UNKNOWN_JOB: &str = "<the job that makes the release>";

/// What starts the workflow a first run writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trigger {
    /// Each published release.
    Release,
    /// Each published release, and a start from the job that makes one.
    Dispatch,
    /// An announce job in the workflow that makes the release.
    Job,
    /// A poll on a schedule.
    Schedule,
}

impl Trigger {
    /// Every trigger, in the order a first run offers them.
    pub(crate) const ALL: [Self; 4] = [Self::Release, Self::Dispatch, Self::Job, Self::Schedule];

    /// Its name, as `--trigger` takes it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Dispatch => "dispatch",
            Self::Job => "job",
            Self::Schedule => "schedule",
        }
    }

    /// What it is, as a first run offers it.
    const fn described(self) -> &'static str {
        match self {
            Self::Release => "herald.yml runs on each published release",
            Self::Dispatch => {
                "herald.yml runs when the job that makes a release starts it with the release's tag"
            }
            Self::Job => {
                "an announce job init prints runs in the release's workflow, after the job that makes the release"
            }
            Self::Schedule => "herald.yml polls hourly and announces each release it has not",
        }
    }

    /// Whether herald.yml announces a release: run on it where its store
    /// allows, or started with its tag.
    pub(crate) const fn announces(self) -> bool {
        matches!(self, Self::Release | Self::Dispatch)
    }
}

/// What starts herald on `ci` for the repository in `directory`, asked as
/// `given` answers it, with what its workflows say: the trigger that
/// announces a release they make where they say, `release` where they make
/// none or it is not known, each said with why. On `store`, the markers
/// store, which keeps no cursors, refuses `schedule`; the actions-cache
/// store, which a run saves on the default branch alone, refuses `release`
/// and `job` and defaults to `dispatch` where a step making a release is
/// read, and to `schedule` where none is.
pub(crate) async fn triggered(
    (ci, directory): (Ci, &Path),
    given: Option<&str>,
    store: &Kept,
    asking: &mut Asking<'_>,
) -> Result<(Trigger, Detected), String> {
    let detected = detected(ci, directory).await;
    let cached = *store == Kept::ActionsCache;
    let (default, why) = match &detected {
        _ if cached => cached_default(ci, &detected),
        Detected::Own(making) => (
            Trigger::Dispatch,
            format!(
                "{} makes a release with the run's own token ({}), and GitHub starts no workflow on a release made so, so herald.yml also runs when that job starts it: dispatch.",
                making.at(ci.directory()),
                making.named
            ),
        ),
        Detected::Unmade => (
            Trigger::Release,
            format!(
                "No workflow in {} makes a release by a step init knows, so herald.yml runs on each published release: release.",
                ci.directory()
            ),
        ),
        Detected::Unsure { why, .. } => (
            Trigger::Release,
            format!(
                "{why}; whether herald.yml runs on that release is not known, so the default is release: answer dispatch or job where it does not."
            ),
        ),
    };
    let offered = ci.triggers();
    if given.is_none() {
        asking.say(&why);
        if !asking.yes {
            for trigger in &offered {
                asking.say(&format!("  {}: {}", trigger.name(), trigger.described()));
            }
        }
    }
    let names = offered
        .iter()
        .map(|trigger| trigger.name())
        .collect::<Vec<_>>()
        .join(", ");
    let trigger = asking
        .answer(
            Question {
                asked: "What starts herald",
                flag: "trigger",
                given,
                default: Some(default.name().to_owned()),
            },
            |answer| {
                let trigger = offered
                    .iter()
                    .copied()
                    .find(|trigger| trigger.name() == answer)
                    .ok_or_else(|| format!("answer one of {names}"))?;
                if *store == Kept::Markers && trigger == Trigger::Schedule {
                    return Err(UNCURSORED.to_owned());
                }
                if cached && matches!(trigger, Trigger::Release | Trigger::Job) {
                    return Err(UNSAVED.to_owned());
                }
                Ok(trigger)
            },
        )
        .await?;
    Ok((trigger, detected))
}

/// The trigger a first run on the actions-cache store defaults to on `ci`,
/// as `detected` names a step making a release, and why: `dispatch` from
/// that step's job, or `schedule` where no step is read.
fn cached_default(ci: Ci, detected: &Detected) -> (Trigger, String) {
    match detected {
        Detected::Own(making)
        | Detected::Unsure {
            making: Some(making),
            ..
        } => (
            Trigger::Dispatch,
            format!(
                "{} makes a release ({}), and {CACHED}, so herald.yml runs there when that job starts it with the release's tag: dispatch.",
                making.at(ci.directory()),
                making.named
            ),
        ),
        Detected::Unmade => (
            Trigger::Schedule,
            format!(
                "No workflow in {} makes a release by a step init knows, and {CACHED}, so herald.yml polls there hourly: schedule.",
                ci.directory()
            ),
        ),
        Detected::Unsure { why, .. } => (
            Trigger::Schedule,
            format!("{why}; {CACHED}, so herald.yml polls there hourly: schedule."),
        ),
    }
}

/// What the operator adds to the workflow that makes the release for
/// `workflow`, as `detected` names that workflow and its job, each line
/// said; none for a trigger that needs nothing added. A GitHub Enterprise
/// Server's CLI token is named where `enterprise` holds.
pub(crate) fn added(
    workflow: &Workflow<'_>,
    detected: &Detected,
    enterprise: bool,
) -> Option<(String, String)> {
    let ci = workflow.ci;
    let making = detected.making();
    let into = making.map_or_else(
        || "the workflow that makes the release".to_owned(),
        |making| format!("{}/{}", ci.directory(), making.file),
    );
    match workflow.trigger {
        Trigger::Release | Trigger::Schedule => None,
        Trigger::Dispatch => {
            let after = making.map_or_else(
                || "the job that makes the release".to_owned(),
                |making| format!("the job {}", making.job),
            );
            Some((
                format!(
                    "Add this step to the end of {after} in {into}, and give that job actions: write in its permissions, so it starts {FILE} for the release it made. {UNTAGGED}"
                ),
                dispatching(enterprise),
            ))
        }
        Trigger::Job => {
            let needs = making.map_or(UNKNOWN_JOB, |making: &Making| making.job.as_str());
            Some((
                format!(
                    "Add this job to {into}: it runs herald once {needs} has made the release. {UNTAGGED}"
                ),
                workflow.job(needs),
            ))
        }
    }
}

/// Whether the GitHub CLI reaches the forge at `api` on `forge` as a
/// GitHub Enterprise Server, which reads `GH_ENTERPRISE_TOKEN`, where
/// github.com and a GHE.com tenant read `GH_TOKEN`.
pub(crate) fn enterprise(forge: Forge, api: Option<&str>) -> bool {
    api.is_some_and(|api| forge.server_api(api))
}

/// `added`, where there is something to add, said under an empty line,
/// its text after.
pub(crate) fn said(added: Option<&(String, String)>, asking: &mut Asking<'_>) {
    if let Some((said, text)) = added {
        asking.say("");
        asking.say(said);
        let _ = write!(asking.out, "{text}");
    }
}

/// What committing `paths` starts, as `trigger` runs herald, on the
/// actions-cache store where `cached`.
pub(crate) fn started(trigger: Trigger, cached: bool, paths: &str) -> String {
    match trigger {
        Trigger::Release => format!("Commit {paths}: each published release then runs herald."),
        Trigger::Dispatch if cached => format!(
            "Commit {paths}: each start of herald.yml with a release's tag then runs herald on the default branch."
        ),
        Trigger::Dispatch => format!(
            "Commit {paths}: each published release then runs herald, and so does each start of herald.yml with a release's tag."
        ),
        Trigger::Job => format!("Commit {paths}."),
        Trigger::Schedule => format!(
            "Commit {paths}: herald then polls hourly and announces each release it has not."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_is_offered_on_github_alone_and_every_trigger_has_its_name() {
        assert_eq!(Ci::Actions.triggers(), Trigger::ALL.to_vec());
        assert_eq!(
            Ci::ForgejoActions.triggers(),
            vec![Trigger::Release, Trigger::Job, Trigger::Schedule]
        );
        let names = Trigger::ALL.map(Trigger::name);
        assert_eq!(names, ["release", "dispatch", "job", "schedule"]);
    }

    #[test]
    fn a_dispatch_on_the_actions_cache_store_runs_on_the_default_branch_alone() {
        assert_eq!(
            started(Trigger::Dispatch, true, "herald.yml"),
            "Commit herald.yml: each start of herald.yml with a release's tag then runs herald on the default branch."
        );
        assert_eq!(
            started(Trigger::Dispatch, false, "herald.yml"),
            "Commit herald.yml: each published release then runs herald, and so does each start of herald.yml with a release's tag."
        );
    }
}
