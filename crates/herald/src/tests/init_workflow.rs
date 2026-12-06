use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use super::init::{asked_where, git, init, key, untried, written};

/// The workflow a first run writes on GitHub.
pub(super) const GITHUB: &str = ".github/workflows/herald.yml";

/// A commit of herald's Action, built at run time.
pub(super) fn commit() -> String {
    "0a".repeat(20)
}

/// The workflow written in `directory` at `file`, where one was.
pub(super) fn workflow(directory: &Path, file: &str) -> Option<String> {
    std::fs::read_to_string(directory.join(file)).ok()
}

/// The `permissions:` entries the config written in `directory` needs a
/// GitHub Actions job to grant its own token, as `herald doctor
/// --permissions --for actions` reads them, each on its line.
fn granted(directory: &Path) -> String {
    let path = directory.join("herald.toml").display().to_string();
    let text = written(directory).unwrap();
    let vars = BTreeMap::new();
    let config = crate::loaded(&path, &text, &vars).unwrap();
    let needs = crate::needs(&path, &text, &vars).unwrap();
    let mut lines = String::new();
    for (entry, _) in herald_config::granted(&config, &needs).entries {
        let _ = writeln!(lines, "  {entry}");
    }
    lines
}

/// The checkout step every workflow a first run writes begins with, as
/// herald's own CI pins it, by its full URL where `full`.
fn checkout(full: bool) -> String {
    let ci = include_str!("../../../../.github/workflows/ci.yml");
    let pinned = ci
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("- uses: actions/checkout@"))
        .unwrap();
    let prefix = if full { "https://github.com/" } else { "" };
    format!(
        "      - uses: {prefix}actions/checkout@{pinned}\n        with:\n          persist-credentials: false\n"
    )
}

#[test]
fn a_github_first_run_writes_a_workflow_pinned_to_the_commit_given_passing_each_secret() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let commit = commit();
    let (done, out) = init(
        directory.path(),
        &["--chat", "slack", "--action", &commit, "--yes"],
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    let permissions = granted(directory.path());
    assert!(permissions.contains("  contents: read\n"), "{permissions}");
    let expected = format!(
        "name: herald\n\non:\n  schedule:\n    - cron: \"17 * * * *\"\n\npermissions:\n{permissions}\nconcurrency:\n  group: herald\n  queue: max\n\njobs:\n  herald:\n    runs-on: ubuntu-latest\n    steps:\n{}      - uses: nightworksio/herald@{commit}\n        with:\n          command: poll\n        env:\n          HERALD_SLACK_WEBHOOK: ${{{{ secrets.HERALD_SLACK_WEBHOOK }}}}\n          HERALD_STORE_KEY: ${{{{ secrets.HERALD_STORE_KEY }}}}\n",
        checkout(false)
    );
    assert_eq!(
        workflow(directory.path(), GITHUB).as_deref(),
        Some(expected.as_str())
    );
    assert!(written(directory.path()).is_some());
    let config = directory.path().join("herald.toml").display().to_string();
    let file = directory.path().join(GITHUB).display().to_string();
    for said in [
        format!("Wrote {config}.\nWrote {file}.\n"),
        format!(
            "Commit {config} and {file}: herald then polls hourly and announces each release it has not."
        ),
        format!("herald --config {config} doctor names anything it still lacks."),
    ] {
        assert!(out.contains(&said));
    }
    assert!(!out.contains("--layer"));
    assert!(!out.contains("  none: "));
}

#[test]
fn a_ghe_com_tenant_queues_each_run_and_a_server_runs_each_release_in_its_own_group() {
    let commit = commit();
    for (origin, forge, group) in [
        (
            "https://acme.ghe.com/owner/app.git",
            &[][..],
            "  group: herald\n  queue: max\n",
        ),
        (
            "https://ghe.example/owner/app.git",
            &["--forge", "github"][..],
            "  group: herald-${{ github.ref_name }}\n",
        ),
    ] {
        let directory = tempfile::tempdir().unwrap();
        git(directory.path(), origin);
        let mut flags = forge.to_vec();
        flags.extend(["--chat", "slack", "--action", commit.as_str(), "--yes"]);
        let (done, out) = init(directory.path(), &flags, "", Some(key()));
        assert_eq!(done, Ok(crate::DONE), "{out}");
        let text = workflow(directory.path(), GITHUB).unwrap();
        assert!(
            text.contains(&format!("\nconcurrency:\n{group}\njobs:\n")),
            "{origin}\n{text}"
        );
    }
}

#[test]
fn a_config_holding_a_rule_polls_hourly_and_grants_what_its_config_needs() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let commit = commit();
    let (done, _) = init(
        directory.path(),
        &[
            "--chat",
            "slack",
            "--announce",
            "herald:review-reminders",
            "--action",
            &commit,
            "--runs-on",
            "self-hosted",
            "--yes",
        ],
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    let text = workflow(directory.path(), GITHUB).unwrap();
    for written in [
        "on:\n  schedule:\n    - cron: \"17 * * * *\"\n\n",
        "  contents: read\n",
        "  pull-requests: read\n",
        "    runs-on: self-hosted\n",
    ] {
        assert!(text.contains(written));
    }
    assert!(text.contains(&format!("permissions:\n{}\n", granted(directory.path()))));
    assert!(
        written(directory.path())
            .unwrap()
            .contains("[sources.app]\nkind = \"github\"\nrepository = \"owner/app\"\ntoken = { secret = \"GITHUB_TOKEN\" }\n")
    );
    assert!(!text.contains("  release:\n"));
    assert!(
        text.ends_with("        with:\n          command: poll\n        env:\n          HERALD_SLACK_WEBHOOK: ${{ secrets.HERALD_SLACK_WEBHOOK }}\n          HERALD_STORE_KEY: ${{ secrets.HERALD_STORE_KEY }}\n"));
}

#[test]
fn a_forgejo_first_run_names_every_action_by_its_full_url_on_a_docker_runner() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "https://codeberg.org/owner/app.git");
    let commit = commit();
    let (done, _) = init(
        directory.path(),
        &["--chat", "slack", "--action", &commit, "--yes"],
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    let text = workflow(directory.path(), ".forgejo/workflows/herald.yml").unwrap();
    for written in [
        "    runs-on: docker\n".to_owned(),
        checkout(true),
        format!("      - uses: https://github.com/nightworksio/herald@{commit}\n"),
        "        env:\n          HERALD_SLACK_WEBHOOK: ${{ secrets.HERALD_SLACK_WEBHOOK }}\n          HERALD_STORE_KEY: ${{ secrets.HERALD_STORE_KEY }}\n          HERALD_STORE_TOKEN: ${{ secrets.HERALD_STORE_TOKEN }}\n".to_owned(),
    ] {
        assert!(text.contains(&written));
    }
    assert!(!directory.path().join(".github").exists());
}

#[test]
fn without_a_release_s_commit_the_action_has_no_default_and_a_bad_one_is_asked_again() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let (done, _) = init(
        directory.path(),
        &["--chat", "slack", "--runs", "actions", "--yes"],
        "",
        Some(key()),
    );
    assert_eq!(
        done,
        Err(
            "The commit of nightworksio/herald its Action is pinned to has no default; give --action"
                .to_owned()
        ));
    assert_eq!(written(directory.path()), None);
    let asked = [
        "--chat",
        "slack",
        "--variant",
        "webhook",
        "--announce",
        "none",
    ];
    let answers = format!("github\n\n\n\n\n\nv1\n{}\nmy runner\n\n\ny\n", commit());
    let (done, out) =
        untried(|trying| asked_where(directory.path(), &asked, &answers, (Some(key()), trying)));
    assert_eq!(done, Ok(crate::DONE));
    for said in [
        "  actions: a GitHub Actions workflow, started as --trigger says\n",
        "  none: no workflow; herald runs on a host of its own\n",
        "Where herald runs [actions]: ",
        "give the commit by its full 40-character lowercase id",
        "The runner label its job runs on [ubuntu-latest]: ",
        "give one label of letters, digits, '-', '_' and '.'",
    ] {
        assert!(out.contains(said));
    }
    assert!(!out.contains("gitlab-ci"));
    assert!(
        workflow(directory.path(), GITHUB)
            .unwrap()
            .contains("    runs-on: ubuntu-latest\n")
    );
}

#[test]
fn an_existing_workflow_is_never_written_over_and_print_shows_both_files() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    std::fs::create_dir_all(directory.path().join(GITHUB).parent().unwrap()).unwrap();
    std::fs::write(directory.path().join(GITHUB), "kept").unwrap();
    let commit = commit();
    let asked = ["--chat", "slack", "--action", &commit, "--yes"];
    let (done, _) = init(directory.path(), &asked, "", Some(key()));
    assert_eq!(
        done,
        Err("--runs: .github/workflows/herald.yml exists, so init writes no workflow over it; --print prints the one it would write, or give --runs none".to_owned())
    );
    assert_eq!(written(directory.path()), None);
    let mut printed = asked.to_vec();
    printed.push("--print");
    let (done, out) = init(directory.path(), &printed, "", None);
    assert_eq!(done, Ok(crate::DONE));
    let config = directory.path().join("herald.toml").display().to_string();
    let file = directory.path().join(GITHUB).display().to_string();
    assert!(out.contains(&format!("==> {config} <==\n#:schema ")));
    assert!(out.contains(&format!("\n\n==> {file} <==\nname: herald\n")));
    assert_eq!(written(directory.path()), None);
    assert_eq!(workflow(directory.path(), GITHUB).as_deref(), Some("kept"));
}

#[test]
fn a_workflow_whose_directory_cannot_be_made_is_said() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    std::fs::write(directory.path().join(".github"), "a file").unwrap();
    let commit = commit();
    let (done, _) = init(
        directory.path(),
        &["--chat", "slack", "--action", &commit, "--yes"],
        "",
        Some(key()),
    );
    let file = directory.path().join(GITHUB).display().to_string();
    assert_eq!(
        done,
        Err(format!("{file} could not be written; nothing was written"))
    );
    assert_eq!(written(directory.path()), None);
}

#[test]
fn gitlab_writes_no_job_and_runs_none_names_the_host_s_doctor_line() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@gitlab.com:group/app.git");
    let asked = [
        "--chat",
        "discord",
        "--variant",
        "bot",
        "--with",
        "channel=1566184281406177531",
    ];
    let (done, _) = init(
        directory.path(),
        &[&asked[..], &["--runs", "gitlab-ci", "--yes"]].concat(),
        "",
        None,
    );
    assert_eq!(
        done,
        Err("--runs: a GitLab job runs herald's release container image pinned by digest, and no build knows that digest, so init writes no GitLab job; give --runs none".to_owned()));
    let (done, out) = init(
        directory.path(),
        &[&asked[..], &["--host", "lambda", "--yes"]].concat(),
        "",
        None,
    );
    assert_eq!(done, Ok(crate::DONE));
    let config = directory.path().join("herald.toml").display().to_string();
    assert!(
        out.contains(&format!("herald --config {config} doctor --layer lambda names what the lambda host serves and anything it still lacks there.")));
    assert!(!directory.path().join(".gitlab").exists());
}

#[test]
fn on_gitlab_the_operator_is_told_why_no_job_is_written_and_picks_a_host() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@gitlab.com:group/app.git");
    let asked = [
        "--chat",
        "discord",
        "--variant",
        "bot",
        "--with",
        "channel=1566184281406177531",
        "--announce",
        "none",
        "--host",
        "deno",
    ];
    let (done, out) = untried(|trying| {
        asked_where(
            directory.path(),
            &asked,
            "gitlab\n\n\n\ngitlab-ci\n\ny\n",
            (None, trying),
        )
    });
    assert_eq!(done, Ok(crate::DONE));
    for said in [
        "  gitlab-ci: a GitLab job runs herald's release container image pinned by digest",
        "Where herald runs [none]: ",
        "doctor --layer deno names what the deno host serves",
    ] {
        assert!(out.contains(said));
    }
    assert!(!out.contains("command: deploy"), "{out}");
}

#[test]
fn a_host_the_action_deploys_is_said_so_on_a_forge_whose_ci_runs_it() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let asked = ["--chat", "slack", "--runs", "none", "--yes", "--host"];
    let deployed = "herald's Action deploys the worker host from a release's attested archive with command: deploy and host: worker; https://github.com/nightworksio/herald/blob/main/deploy/README.md#from-the-action says how.";
    let (done, out) = init(
        directory.path(),
        &[&asked[..], &["worker"]].concat(),
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(out.contains(deployed), "{out}");
    std::fs::remove_file(directory.path().join("herald.toml")).unwrap();
    let (done, out) = init(
        directory.path(),
        &[&asked[..], &["lambda"]].concat(),
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(!out.contains("command: deploy"), "{out}");
}

#[test]
fn a_host_or_a_pin_given_for_the_other_way_of_running_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let commit = commit();
    for (asked, why) in [
        (
            vec!["--runs", "none", "--action", &commit],
            "--action, --runs-on and --trigger hold for the workflow init writes; leave them out with --runs none",
        ),
        (
            vec!["--runs", "none", "--runs-on", "docker"],
            "--action, --runs-on and --trigger hold for the workflow init writes; leave them out with --runs none",
        ),
        (
            vec!["--runs", "none", "--trigger", "job"],
            "--action, --runs-on and --trigger hold for the workflow init writes; leave them out with --runs none",
        ),
        (
            vec!["--host", "server", "--action", &commit],
            "--host names the host herald runs on where no workflow runs it; give --runs none, or leave it out",
        ),
        (
            vec!["--runs", "gitlab-ci"],
            "--runs: answer one of actions, none",
        ),
    ] {
        let (done, _) = init(
            directory.path(),
            &[&["--chat", "slack", "--yes"][..], &asked].concat(),
            "",
            Some(key()),
        );
        assert_eq!(done, Err(why.to_owned()));
        assert_eq!(written(directory.path()), None);
    }
}
