use std::path::Path;

use super::init::{asked_where, git, init, key, untried, written};
use super::init_workflow::{GITHUB, commit, workflow};

/// The release workflow of the repository in `directory`, as `text`.
fn releasing(directory: &Path, text: &str) {
    let dir = directory.join(".github/workflows");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("release.yml"), text).unwrap();
}

/// A release workflow whose job `publish` makes the release on line 12
/// with `token`.
fn published(token: &str) -> String {
    format!(
        "name: release\non:\n  push:\n    tags: [\"v*\"]\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n      - env:\n          GH_TOKEN: {token}\n        run: |\n          gh release create \"$GITHUB_REF_NAME\"\n"
    )
}

/// A first run on GitHub of a Slack webhook, whose records the
/// actions-cache store keeps, as `more` adds to it.
fn slack<'a>(commit: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    [&["--chat", "slack", "--action", commit][..], more].concat()
}

/// A first run on GitHub of a Slack bot, whose records its posts keep, as
/// `more` adds to it.
fn bot<'a>(commit: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    slack(
        commit,
        &[
            &["--variant", "bot", "--with", "channel=C0123456789"][..],
            more,
        ]
        .concat(),
    )
}

#[test]
fn a_release_made_with_the_run_s_own_token_defaults_to_dispatch_and_prints_the_step() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    releasing(directory.path(), &published("${{ github.token }}"));
    let commit = commit();
    let (done, out) = init(directory.path(), &bot(&commit, &["--yes"]), "", Some(key()));
    assert_eq!(done, Ok(crate::DONE));
    let text = workflow(directory.path(), GITHUB).unwrap();
    for written in [
        "on:\n  release:\n    types: [published]\n  workflow_dispatch:\n    inputs:\n      tag:\n        description: The release to announce, by its tag.\n        required: true\n        type: string\n\n",
        "        with:\n          tag: ${{ inputs.tag }}\n",
    ] {
        assert!(text.contains(written), "{text}");
    }
    for said in [
        ".github/workflows/release.yml:12 makes a release with the run's own token (gh release create), and GitHub starts no workflow on a release made so, so herald.yml also runs when that job starts it: dispatch.\n",
        "each published release then runs herald, and so does each start of herald.yml with a release's tag.\n",
        "Add this step to the end of the job publish in .github/workflows/release.yml, and give that job actions: write in its permissions, so it starts herald.yml for the release it made.",
        "      - name: Start herald for the release\n        env:\n          GH_TOKEN: ${{ github.token }}\n          TAG: ${{ github.ref_name }}\n        run: gh workflow run herald.yml --repo \"${GITHUB_SERVER_URL#https://}/${GITHUB_REPOSITORY}\" --field tag=\"${TAG}\"\n",
    ] {
        assert!(out.contains(said), "{out}");
    }
}

#[test]
fn a_github_enterprise_server_s_step_names_the_token_its_cli_reads() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@ghes.example:owner/app.git");
    releasing(directory.path(), &published("${{ secrets.GITHUB_TOKEN }}"));
    let commit = commit();
    let (done, out) = init(
        directory.path(),
        &slack(
            &commit,
            &[
                "--forge",
                "github",
                "--api",
                "https://ghes.example/api/v3",
                "--print",
                "--yes",
            ],
        ),
        "",
        None,
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(out.contains("          GH_ENTERPRISE_TOKEN: ${{ github.token }}\n"));
    assert!(!out.contains("GH_TOKEN"));
    assert_eq!(written(directory.path()), None);
}

#[test]
fn a_token_it_cannot_classify_is_a_doubt_said_and_release_unasked() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    releasing(directory.path(), &published("${{ secrets.RELEASE_PAT }}"));
    let commit = commit();
    let (done, out) = init(directory.path(), &bot(&commit, &["--yes"]), "", Some(key()));
    assert_eq!(done, Ok(crate::DONE));
    assert!(out.contains(".github/workflows/release.yml:12 makes a release (gh release create) with ${{ secrets.RELEASE_PAT }}, a token init cannot classify; whether herald.yml runs on that release is not known, so the default is release: answer dispatch or job where it does not.\n"));
    assert!(out.contains("each published release then runs herald.\n"));
    assert!(!out.contains("  dispatch: "));
    let text = workflow(directory.path(), GITHUB).unwrap();
    assert!(!text.contains("workflow_dispatch"));
}

#[test]
fn dispatch_without_a_step_making_the_release_names_where_its_step_goes() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let commit = commit();
    let (done, out) = init(
        directory.path(),
        &slack(&commit, &["--trigger", "dispatch", "--print", "--yes"]),
        "",
        None,
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(
        out.contains("Add this step to the end of the job that makes the release in the workflow that makes the release, and give that job actions: write in its permissions"),
        "{out}"
    );
}

#[test]
fn a_workflow_directory_init_cannot_read_through_is_a_doubt() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    std::fs::create_dir_all(
        directory
            .path()
            .join(".github/workflows")
            .join("release.yml"),
    )
    .unwrap();
    let commit = commit();
    let (done, out) = init(
        directory.path(),
        &bot(&commit, &["--print", "--yes"]),
        "",
        None,
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(
        out.contains("/.github/workflows/release.yml could not be read: "),
        "{out}"
    );
    assert!(out.contains(", so it is not known whether a workflow makes a release; whether herald.yml runs on that release is not known, so the default is release: answer dispatch or job where it does not.\n"), "{out}");
}

#[test]
fn in_doubt_the_operator_is_asked_and_a_job_is_printed_and_no_workflow_written() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    releasing(directory.path(), &published("${{ secrets.RELEASE_PAT }}"));
    let commit = commit();
    let asked = slack(
        &commit,
        &[
            "--variant",
            "bot",
            "--with",
            "channel=C0123456789",
            "--announce",
            "none",
            "--runs-on",
            "ubuntu-latest",
        ],
    );
    let (done, out) = untried(|trying| {
        asked_where(
            directory.path(),
            &asked,
            "github\n\n\n\n\n\nnightly\njob\ny\n",
            (Some(key()), trying),
        )
    });
    assert_eq!(done, Ok(crate::DONE), "{out}");
    let config = directory.path().join("herald.toml").display().to_string();
    for said in [
        "  release: herald.yml runs on each published release\n",
        "  dispatch: herald.yml runs when the job that makes a release starts it with the release's tag\n",
        "What starts herald [release]: ",
        "answer one of release, dispatch, job, schedule\n",
        &format!("Commit {config}.\n"),
        "Add this job to .github/workflows/release.yml: it runs herald once publish has made the release.",
        "  announce:\n    needs: [publish]\n    runs-on: ubuntu-latest\n    permissions:\n      contents: read\n    concurrency:\n      group: herald\n      queue: max\n    steps:\n",
        &format!(
            "      - uses: nightworksio/herald@{commit}\n        with:\n          tag: ${{{{ github.ref_name }}}}\n        env:\n"
        ),
    ] {
        assert!(out.contains(said), "{said}\n{out}");
    }
    assert!(written(directory.path()).is_some());
    assert_eq!(workflow(directory.path(), GITHUB), None);
}

#[test]
fn a_job_with_a_config_that_polls_writes_a_scheduled_workflow_alone() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "https://codeberg.org/owner/app.git");
    let commit = commit();
    let (done, out) = init(
        directory.path(),
        &slack(
            &commit,
            &[
                "--announce",
                "herald:review-reminders",
                "--trigger",
                "job",
                "--yes",
            ],
        ),
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    let text = workflow(directory.path(), ".forgejo/workflows/herald.yml").unwrap();
    assert!(text.starts_with("name: herald\n\non:\n  schedule:\n    - cron: \"17 * * * *\"\n\npermissions:\n  contents: read\n\n"));
    assert!(text.contains("        with:\n          command: poll\n"));
    assert!(out.contains("    needs: [<the job that makes the release>]\n"));
    assert!(out.contains("    concurrency:\n      group: herald\n    steps:\n"));
    assert!(out.contains("Add this job to the workflow that makes the release:"));
    assert!(!out.contains("No workflow in"));
}

#[test]
fn the_actions_cache_store_refuses_release_and_job_and_polls_or_is_dispatched() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let commit = commit();
    let (done, out) = init(
        directory.path(),
        &slack(&commit, &["--print", "--yes"]),
        "",
        None,
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(out.contains("No workflow in .github/workflows makes a release by a step init knows, and the actions-cache store saves records only from a run on the default branch, so herald.yml polls there hourly: schedule.\n"), "{out}");
    assert!(out.contains("\non:\n  schedule:\n"), "{out}");
    releasing(directory.path(), &published("${{ secrets.RELEASE_PAT }}"));
    let unsaved = "--trigger: the actions-cache store saves records only from a run on the default branch, and a run on a release or in the release's workflow is on its tag, so it saves nothing; answer dispatch, which starts herald.yml on the default branch, or schedule";
    for trigger in ["release", "job"] {
        let (done, _) = init(
            directory.path(),
            &slack(&commit, &["--trigger", trigger, "--yes"]),
            "",
            Some(key()),
        );
        assert_eq!(done, Err(unsaved.to_owned()));
        assert_eq!(written(directory.path()), None);
    }
    let (done, out) = init(
        directory.path(),
        &slack(&commit, &["--yes"]),
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(out.contains(".github/workflows/release.yml:12 makes a release (gh release create), and the actions-cache store saves records only from a run on the default branch, so herald.yml runs there when that job starts it with the release's tag: dispatch.\n"), "{out}");
    assert!(
        out.contains(
            "Add this step to the end of the job publish in .github/workflows/release.yml"
        )
    );
    let text = workflow(directory.path(), GITHUB).unwrap();
    assert!(text.starts_with("name: herald\n\non:\n  workflow_dispatch:\n"));
    assert!(!text.contains("  release:\n"));
}

#[test]
fn the_actions_cache_store_polls_where_a_workflow_it_cannot_read_leaves_the_release_unknown() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    releasing(directory.path(), "jobs: [\n");
    let commit = commit();
    let (done, out) = init(
        directory.path(),
        &slack(&commit, &["--print", "--yes"]),
        "",
        None,
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(
        out.contains(".github/workflows/release.yml is not read, which is not YAML ("),
        "{out}"
    );
    assert!(out.contains(", so it is not known whether it makes a release; the actions-cache store saves records only from a run on the default branch, so herald.yml polls there hourly: schedule.\n"), "{out}");
    assert!(out.contains("\non:\n  schedule:\n"), "{out}");
}

#[test]
fn schedule_polls_alone_and_is_refused_on_the_markers_store() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let commit = commit();
    let (done, out) = init(
        directory.path(),
        &slack(&commit, &["--trigger", "schedule", "--yes"]),
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    let text = workflow(directory.path(), GITHUB).unwrap();
    assert!(text.starts_with("name: herald\n\non:\n  schedule:\n    - cron: \"17 * * * *\"\n\npermissions:\n  contents: read\n\n"));
    assert!(text.contains("        with:\n          command: poll\n"));
    assert!(out.contains("herald then polls hourly and announces each release it has not.\n"));
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let (done, _) = init(
        directory.path(),
        &[
            "--chat",
            "discord",
            "--variant",
            "bot",
            "--with",
            "channel=1566184281406177531",
            "--action",
            &commit,
            "--trigger",
            "schedule",
            "--yes",
        ],
        "",
        None,
    );
    assert_eq!(
        done,
        Err("--trigger: herald poll stops on the markers store, which keeps no cursors, so schedule announces nothing there; answer another trigger".to_owned())
    );
    assert_eq!(written(directory.path()), None);
}

#[test]
fn a_preset_holding_a_rule_is_refused_on_the_markers_store() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "git@github.com:owner/app.git");
    let (done, _) = init(
        directory.path(),
        &[
            "--chat",
            "discord",
            "--variant",
            "bot",
            "--with",
            "channel=1566184281406177531",
            "--announce",
            "herald:review-reminders",
            "--yes",
        ],
        "",
        None,
    );
    assert_eq!(
        done,
        Err("--announce: herald:review-reminders holds a rule or a report, which herald poll runs from cursors, and the markers store keeps none; leave it out, or answer a way in whose store keeps cursors, as actions-cache does".to_owned())
    );
    assert_eq!(written(directory.path()), None);
}

#[test]
fn forgejo_offers_no_dispatch_and_doubts_any_release_its_workflows_make() {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), "https://codeberg.org/owner/app.git");
    let commit = commit();
    let (done, _) = init(
        directory.path(),
        &slack(&commit, &["--trigger", "dispatch", "--yes"]),
        "",
        Some(key()),
    );
    assert_eq!(
        done,
        Err("--trigger: answer one of release, job, schedule".to_owned())
    );
    let dir = directory.path().join(".forgejo/workflows");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("release.yaml"),
        "on: push\njobs:\n  release:\n    steps:\n      - uses: actions/forgejo-release@v2\n        with:\n          direction: upload\n",
    )
    .unwrap();
    let (done, out) = init(
        directory.path(),
        &slack(&commit, &["--yes"]),
        "",
        Some(key()),
    );
    assert_eq!(done, Ok(crate::DONE));
    assert!(out.contains(".forgejo/workflows/release.yaml:5 makes a release (actions/forgejo-release) with the run's own token, and Forgejo documents no rule on whether a release a workflow makes starts another; whether herald.yml runs on that release is not known, so the default is release"));
}
