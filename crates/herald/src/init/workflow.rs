//! The workflow a first run writes beside its config, pinned to a commit
//! of herald's Action (ADR-0091 decisions 3 and 5).

use std::fmt::Write as _;

use herald_kinds::Entry;
use herald_sources_forge::Forge;

use super::trigger::Trigger;

/// The commit and the release tag a release build of herald was made
/// from, as its release workflow sets them; none in any other build.
pub(crate) const RELEASED: Option<Released> =
    released(option_env!("HERALD_COMMIT"), option_env!("HERALD_RELEASE"));

/// The release `commit` and `tag` name, where both are given.
const fn released(commit: Option<&'static str>, tag: Option<&'static str>) -> Option<Released> {
    match (commit, tag) {
        (Some(commit), Some(tag)) => Some(Released { commit, tag }),
        _ => None,
    }
}

/// herald's own CI workflow, whose pin of the checkout Action a first
/// run's workflow takes.
const OWN_CI: &str = include_str!("../../../../.github/workflows/ci.yml");

/// The name of the workflow a first run writes.
pub(crate) const FILE: &str = "herald.yml";

/// The cron a first run's workflow polls on where its config holds a rule
/// or a report: hourly, off the hour.
pub(crate) const POLL_CRON: &str = "17 * * * *";

/// The answer that names GitLab's CI, whose job a first run does not write.
pub(crate) const GITLAB_CI: &str = "gitlab-ci";

/// Why a first run writes no GitLab job.
pub(crate) const UNIMAGED: &str = "a GitLab job runs herald's release container image pinned by digest, and no build knows that digest, so init writes no GitLab job; give --runs none";

/// The commit and the tag of a release of herald.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Released {
    /// The commit the release was built from.
    pub(crate) commit: &'static str,
    /// Its tag, such as `v0.1.0`.
    pub(crate) tag: &'static str,
}

/// The CI a first run writes a workflow for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ci {
    /// GitHub Actions.
    Actions,
    /// Forgejo Actions.
    ForgejoActions,
}

impl Ci {
    /// The CI `forge` runs its own workflows on, where a first run writes
    /// one there.
    pub(crate) const fn of(forge: Forge) -> Option<Self> {
        match forge {
            Forge::GitHub => Some(Self::Actions),
            Forge::Forgejo => Some(Self::ForgejoActions),
            Forge::GitLab => None,
        }
    }

    /// Its name, as `--runs` takes it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Actions => "actions",
            Self::ForgejoActions => "forgejo-actions",
        }
    }

    /// What it is, as a first run offers it.
    pub(crate) const fn described(self) -> &'static str {
        match self {
            Self::Actions => "a GitHub Actions workflow, started as --trigger says",
            Self::ForgejoActions => "a Forgejo Actions workflow, started as --trigger says",
        }
    }

    /// The workflow's path in the repository: [`FILE`] in its directory.
    pub(crate) fn file(self) -> String {
        format!("{}/{FILE}", self.directory())
    }

    /// The directory of the repository's workflows.
    pub(crate) const fn directory(self) -> &'static str {
        match self {
            Self::Actions => ".github/workflows",
            Self::ForgejoActions => ".forgejo/workflows",
        }
    }

    /// The triggers a first run offers here: all on GitHub; on Forgejo all
    /// but `dispatch`, as Forgejo documents no token a release's job may
    /// start a workflow with.
    pub(crate) fn triggers(self) -> Vec<Trigger> {
        Trigger::ALL
            .into_iter()
            .filter(|trigger| self == Self::Actions || *trigger != Trigger::Dispatch)
            .collect()
    }

    /// The runner label a job asks where none is given.
    pub(crate) const fn runner(self) -> &'static str {
        match self {
            Self::Actions => "ubuntu-latest",
            Self::ForgejoActions => "docker",
        }
    }

    /// Whether herald's Action, pinned to a release's commit, runs that
    /// release with no `release` input: GitHub names the pin as
    /// `github.action_ref`, so a moved pin moves the release with it.
    const fn follows_its_pin(self) -> bool {
        matches!(self, Self::Actions)
    }

    /// How a step names an Action of GitHub's at `reference`: by itself on
    /// GitHub, by its full URL elsewhere.
    fn action(self, reference: &str) -> String {
        match self {
            Self::Actions => reference.to_owned(),
            Self::ForgejoActions => format!("https://github.com/{reference}"),
        }
    }
}

/// The checkout Action and its pin, as herald's own CI names it.
pub(crate) fn checkout() -> &'static str {
    OWN_CI
        .lines()
        .find_map(|line| {
            line.trim_start()
                .strip_prefix("- uses: ")
                .filter(|uses| uses.starts_with("actions/checkout@"))
        })
        .unwrap_or_default()
}

/// Whether `commit` is a full commit id, as a pin takes it.
pub(crate) fn pinnable(commit: &str) -> bool {
    commit.len() == 40
        && commit
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Whether `label` is a runner label a workflow may name unquoted.
pub(crate) fn labelled(label: &str) -> bool {
    label.starts_with(|first: char| first.is_ascii_alphanumeric())
        && label
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || matches!(one, '-' | '_' | '.'))
}

/// The workflow a first run writes.
pub(crate) struct Workflow<'a> {
    /// The CI it runs on.
    pub(crate) ci: Ci,
    /// The commit of herald's Action it is pinned to.
    pub(crate) commit: &'a str,
    /// The release of herald that commit is, where it is one.
    pub(crate) release: Option<&'a str>,
    /// The runner label its job asks.
    pub(crate) runner: &'a str,
    /// The config's file in the repository, where it is not `herald.toml`.
    pub(crate) config: Option<&'a str>,
    /// The secrets the run reads, each passed from the forge's own.
    pub(crate) secrets: &'a [&'a str],
    /// Whether its config holds a rule or a report, which it polls for.
    pub(crate) polls: bool,
    /// The entries of its job's `permissions:`, as the config needs them
    /// granted to the job's own token.
    pub(crate) permissions: Vec<Entry>,
    /// Whether its store keeps the records in the Actions cache, which a
    /// run saves only on the default branch, so it runs on no release.
    pub(crate) cached: bool,
    /// What starts it.
    pub(crate) trigger: Trigger,
    /// Whether GitHub itself runs the forge: github.com or a GHE.com
    /// tenant, whose concurrency group queues every pending run.
    pub(crate) hosted: bool,
}

impl Workflow<'_> {
    /// Whether it runs on a schedule, polling.
    fn scheduled(&self) -> bool {
        self.polls || self.trigger == Trigger::Schedule
    }

    /// Whether it runs on a published release.
    fn on_release(&self) -> bool {
        self.trigger.announces() && !self.cached
    }

    /// Its `permissions:` entries, each on a line under `indent`.
    fn granted(&self, indent: &str) -> String {
        let mut text = String::new();
        for entry in &self.permissions {
            let _ = writeln!(text, "{indent}{entry}");
        }
        text
    }

    /// Whether it is written at all: not where the release's workflow
    /// runs its announce job and nothing is polled.
    pub(crate) fn written(&self) -> bool {
        self.trigger != Trigger::Job || self.polls
    }

    /// Its concurrency group: one that queues every pending run where
    /// GitHub itself runs the forge; one per release on a GitHub Enterprise
    /// Server, which takes no `queue` and cancels a group's pending run when
    /// a later one arrives, the release a dispatch names by its `tag` input;
    /// and one on Forgejo.
    const fn concurrency(&self) -> &'static str {
        match (self.ci, self.hosted, self.trigger) {
            (Ci::Actions, true, _) => "  group: herald\n  queue: max\n",
            (Ci::Actions, false, Trigger::Dispatch) => {
                "  group: herald-${{ inputs.tag || github.ref_name }}\n"
            }
            (Ci::Actions, false, _) => "  group: herald-${{ github.ref_name }}\n",
            (Ci::ForgejoActions, _, _) => "  group: herald\n",
        }
    }

    /// Its text.
    pub(crate) fn text(&self) -> String {
        let announces = self.trigger.announces();
        let mut text = String::from("name: herald\n\non:\n");
        if self.on_release() {
            text.push_str("  release:\n    types: [published]\n");
        }
        if self.trigger == Trigger::Dispatch {
            text.push_str("  workflow_dispatch:\n    inputs:\n      tag:\n        description: The release to announce, by its tag.\n        required: true\n        type: string\n");
        }
        if self.scheduled() {
            let _ = write!(text, "  schedule:\n    - cron: \"{POLL_CRON}\"\n");
        }
        text.push_str("\npermissions:\n");
        text.push_str(&self.granted("  "));
        let _ = write!(
            text,
            "\nconcurrency:\n{}\njobs:\n  herald:\n",
            self.concurrency()
        );
        let _ = writeln!(text, "    runs-on: {}\n    steps:", self.runner);
        let mut with = Vec::new();
        match (self.scheduled(), announces) {
            (true, true) => with.push(
                "command: ${{ github.event_name == 'schedule' && 'poll' || 'announce' }}"
                    .to_owned(),
            ),
            (true, false) => with.push("command: poll".to_owned()),
            _ => {}
        }
        if self.trigger == Trigger::Dispatch {
            with.push("tag: ${{ inputs.tag }}".to_owned());
        }
        text.push_str(&self.steps(with));
        text
    }

    /// The announce job the release's workflow runs once the job `needs`
    /// names has made the release, announcing it by the tag the run is on,
    /// with the workflow's own permissions and concurrency group.
    pub(crate) fn job(&self, needs: &str) -> String {
        let mut concurrency = String::new();
        for line in self.concurrency().lines() {
            let _ = writeln!(concurrency, "    {line}");
        }
        let mut text = format!(
            "  announce:\n    needs: [{needs}]\n    runs-on: {}\n    permissions:\n{}    concurrency:\n{concurrency}    steps:\n",
            self.runner,
            self.granted("      ")
        );
        text.push_str(&self.steps(vec!["tag: ${{ github.ref_name }}".to_owned()]));
        text
    }

    /// The checkout step and herald's, whose `with` holds `with`, then the
    /// config and the release, and whose `env` passes each secret.
    fn steps(&self, mut with: Vec<String>) -> String {
        let mut text = String::new();
        let _ = writeln!(
            text,
            "      - uses: {}\n        with:\n          persist-credentials: false",
            self.ci.action(checkout())
        );
        let herald = crate::actions_policy::herald_action();
        let _ = write!(
            text,
            "      - uses: {}",
            self.ci.action(&format!("{herald}@{}", self.commit))
        );
        if let Some(release) = self.release {
            let _ = write!(text, " # {release}");
        }
        text.push('\n');
        if let Some(config) = self.config {
            with.push(format!("config: {}", serde_json::Value::from(config)));
        }
        if let (Some(release), false) = (self.release, self.ci.follows_its_pin()) {
            with.push(format!("release: {release}"));
        }
        if !with.is_empty() {
            text.push_str("        with:\n");
            for line in with {
                let _ = writeln!(text, "          {line}");
            }
        }
        if !self.secrets.is_empty() {
            text.push_str("        env:\n");
            for secret in self.secrets {
                let _ = writeln!(text, "          {secret}: ${{{{ secrets.{secret} }}}}");
            }
        }
        text
    }
}

/// The step that starts the workflow [`FILE`] for the release its job made,
/// by the GitHub CLI with the run's own token, which a GitHub Enterprise
/// Server reads where `enterprise` holds.
pub(crate) fn dispatching(enterprise: bool) -> String {
    let token = if enterprise {
        "GH_ENTERPRISE_TOKEN"
    } else {
        "GH_TOKEN"
    };
    format!(
        "      - name: Start herald for the release\n        env:\n          {token}: ${{{{ github.token }}}}\n          TAG: ${{{{ github.ref_name }}}}\n        run: gh workflow run {FILE} --repo \"${{GITHUB_SERVER_URL#https://}}/${{GITHUB_REPOSITORY}}\" --field tag=\"${{TAG}}\"\n"
    )
}

#[cfg(test)]
mod tests {
    use herald_kinds::JobPermission;

    use super::*;

    /// The entries of a job that reads the repository alone.
    const READ: &[Entry] = &[Entry::read(JobPermission::Contents)];

    #[test]
    fn a_release_is_named_only_by_its_commit_and_its_tag_together() {
        assert_eq!(
            released(Some("c"), Some("v0.1.0")),
            Some(Released {
                commit: "c",
                tag: "v0.1.0"
            })
        );
        assert_eq!(released(Some("c"), None), None);
        assert_eq!(released(None, Some("v0.1.0")), None);
    }

    #[test]
    fn a_release_pins_its_own_commit_and_downloads_its_own_binary() {
        let workflow = Workflow {
            ci: Ci::ForgejoActions,
            commit: &"c".repeat(40),
            release: Some("v0.1.0"),
            runner: "docker",
            config: Some("announce.toml"),
            secrets: &["HERALD_SLACK_WEBHOOK"],
            polls: false,
            permissions: READ.to_vec(),
            cached: false,
            trigger: Trigger::Release,
            hosted: true,
        };
        let text = workflow.text();
        let commit = "c".repeat(40);
        assert!(
            text.contains(&format!(
                "      - uses: https://github.com/nightworksio/herald@{commit} # v0.1.0\n        with:\n          config: \"announce.toml\"\n          release: v0.1.0\n        env:\n          HERALD_SLACK_WEBHOOK: ${{{{ secrets.HERALD_SLACK_WEBHOOK }}}}\n"
            )));
        assert!(text.contains(&format!(
            "      - uses: https://github.com/{}\n",
            checkout()
        )));
        assert!(!text.contains("schedule"));
    }

    #[test]
    fn a_github_workflow_runs_the_release_its_pin_is_on() {
        let workflow = Workflow {
            ci: Ci::Actions,
            commit: &"c".repeat(40),
            release: Some("v0.1.0"),
            runner: "ubuntu-latest",
            config: None,
            secrets: &["HERALD_SLACK_WEBHOOK"],
            polls: false,
            permissions: READ.to_vec(),
            cached: false,
            trigger: Trigger::Release,
            hosted: true,
        };
        let text = workflow.text();
        assert!(text.contains(&format!(
            "      - uses: nightworksio/herald@{} # v0.1.0\n        env:\n",
            "c".repeat(40)
        )));
        assert!(!text.contains("release: v0.1.0"));
    }

    #[test]
    fn a_config_naming_no_secret_passes_none() {
        let workflow = Workflow {
            ci: Ci::Actions,
            commit: &"c".repeat(40),
            release: None,
            runner: "ubuntu-latest",
            config: None,
            secrets: &[],
            polls: false,
            permissions: READ.to_vec(),
            cached: false,
            trigger: Trigger::Release,
            hosted: true,
        };
        let text = workflow.text();
        assert!(!text.contains("env:"));
        assert!(text.ends_with(&format!(
            "      - uses: nightworksio/herald@{}\n",
            "c".repeat(40)
        )));
    }

    #[test]
    fn github_itself_queues_each_run_and_a_server_runs_each_release_in_its_own_group() {
        for (ci, hosted, trigger, group) in [
            (
                Ci::Actions,
                true,
                Trigger::Dispatch,
                "  group: herald\n  queue: max\n",
            ),
            (
                Ci::Actions,
                false,
                Trigger::Release,
                "  group: herald-${{ github.ref_name }}\n",
            ),
            (
                Ci::Actions,
                false,
                Trigger::Dispatch,
                "  group: herald-${{ inputs.tag || github.ref_name }}\n",
            ),
            (
                Ci::ForgejoActions,
                true,
                Trigger::Release,
                "  group: herald\n",
            ),
            (
                Ci::ForgejoActions,
                false,
                Trigger::Release,
                "  group: herald\n",
            ),
        ] {
            let workflow = Workflow {
                ci,
                commit: &"c".repeat(40),
                release: None,
                runner: ci.runner(),
                config: None,
                secrets: &[],
                polls: false,
                permissions: READ.to_vec(),
                cached: false,
                trigger,
                hosted,
            };
            assert!(
                workflow
                    .text()
                    .contains(&format!("\nconcurrency:\n{group}\njobs:\n")),
                "{ci:?} {hosted} {trigger:?}"
            );
        }
    }

    #[test]
    fn a_polling_workflow_polls_on_its_schedule_and_announces_otherwise() {
        let commands: Vec<String> = [Trigger::Release, Trigger::Schedule]
            .into_iter()
            .map(|trigger| {
                let text = Workflow {
                    ci: Ci::Actions,
                    commit: &"c".repeat(40),
                    release: None,
                    runner: "ubuntu-latest",
                    config: None,
                    secrets: &[],
                    polls: true,
                    permissions: READ.to_vec(),
                    cached: false,
                    trigger,
                    hosted: true,
                }
                .text();
                text.lines()
                    .find_map(|line| line.trim().strip_prefix("command: "))
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            commands,
            [
                "${{ github.event_name == 'schedule' && 'poll' || 'announce' }}",
                "poll"
            ]
        );
    }

    #[test]
    fn the_checkout_a_workflow_takes_is_pinned_by_commit() {
        let (action, pin) = checkout().split_once('@').unwrap();
        assert_eq!(action, "actions/checkout");
        assert!(pinnable(pin.split(' ').next().unwrap()));
    }

    #[test]
    fn a_commit_is_pinned_by_its_full_lowercase_id_and_a_label_is_plain() {
        assert!(pinnable(&"0a".repeat(20)));
        for refused in ["0a".repeat(19), "0A".repeat(20), "0g".repeat(20)] {
            assert!(!pinnable(&refused));
        }
        assert!(labelled("ubuntu-24.04_arm"));
        for refused in ["", "-x", "a b", "a:b", "a\"b"] {
            assert!(!labelled(refused));
        }
    }

    #[test]
    fn gitlab_runs_no_workflow_a_first_run_writes() {
        assert_eq!(Ci::of(Forge::GitLab), None);
        assert_eq!(Ci::of(Forge::GitHub), Some(Ci::Actions));
        assert_eq!(Ci::of(Forge::Forgejo), Some(Ci::ForgejoActions));
    }
}
