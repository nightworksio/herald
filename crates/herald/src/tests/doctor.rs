use super::world::*;
use crate::*;

/// What `doctor` said with `args` over `setup`, its config's path written as
/// `herald.toml`, but for what `[files] allowed` may reach, which
/// `tests::files` judges.
fn doctored(setup: &Setup, args: &[&str]) -> (u8, String) {
    let run = herald(setup, &World::default(), args);
    let path = setup.directory.path().join("herald.toml");
    let said: String = run
        .out
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("[files] allowed may name"))
        .collect();
    (
        run.code,
        said.replace(&path.display().to_string(), "herald.toml"),
    )
}

/// What `doctor` says of a config with nothing to name.
const READS: &str = "herald.toml reads, its names resolve and its templates render.\n";

/// What `doctor` says of the Actions cache.
const REFS: &str = "The Actions cache keeps what a run saves for runs on its ref, every run restoring what a run on the default branch saved, and drops what no run reads for a week: herald saves its records only from a run on the default branch, and a run on a tag, a pull request or another branch reads them and writes none. Announce a release from the default branch: the release's workflow dispatches herald's there.\n";

/// What `doctor` says of the git-branch store.
const LISTED: &str = "Each kind of record is one directory on the branch, listed in one answer of GitHub's Git Trees API, which GitHub cuts short past its own limit: a directory that outgrows it can no longer be listed. Keep few records with the store's retention, or choose a database for many.\n";

/// What `doctor` says of markers keyed by a destination's credential.
const DERIVED: &str = "Each post's markers are keyed by its destination's credential, as no [markers] key is set. Rotating that credential forgets every earlier marker, so an announcement made before the rotation can be posted again on a store that has only markers. Set [markers] key = { secret = \"HERALD_MARKER_SECRET\" } to keep them.\n";

#[test]
fn doctor_names_the_stores_each_host_keeps_records_in() {
    let sqlite = setup(&CONFIG.replace("kind = \"git-branch\"", "kind = \"sqlite\""));
    let unserved = |kinds: &str| {
        Some(format!(
            "store.kind: keeping records in sqlite cannot be served: this herald keeps records in {kinds}; set [store] kind to one of them. The actions layer is the first that serves it."
        ))
    };
    let named: Vec<(&str, Option<String>)> = [
        "node",
        "worker",
        "deno",
        "wasi",
        "spin",
        "spin-postgres",
        "fastly",
    ]
    .into_iter()
    .map(|host| {
        let (_, out) = doctored(&sqlite, &["doctor", "--layer", host]);
        let line = out
            .lines()
            .find(|line| line.starts_with("store.kind: "))
            .map(ToOwned::to_owned);
        (host, line)
    })
    .collect();
    assert_eq!(
        named,
        [
            ("node", None),
            (
                "worker",
                unserved(
                    "d1, durable-object, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers or repo-variables"
                )
            ),
            (
                "deno",
                unserved(
                    "deno-kv, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers or repo-variables"
                )
            ),
            (
                "wasi",
                unserved(
                    "dynamodb, git-branch, forgejo-branch, gitlab-branch, markers or repo-variables"
                )
            ),
            ("spin", None),
            (
                "spin-postgres",
                unserved(
                    "postgres, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers or repo-variables"
                )
            ),
            (
                "fastly",
                unserved(
                    "fastly-kv, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers or repo-variables"
                )
            ),
        ]
    );
}

#[test]
fn doctor_names_what_the_config_leaves_to_chance() {
    assert_eq!(
        doctored(&setup(CONFIG), &["doctor", "--layer", "actions"]),
        (DONE, format!("{READS}{DERIVED}{LISTED}"))
    );
    let keyed = setup(&format!(
        "{CONFIG}[markers]\nkey = {{ secret = \"HERALD_MARKER_SECRET\" }}\n"
    ));
    assert_eq!(
        doctored(&keyed, &["doctor"]),
        (
            DONE,
            format!(
                "{READS}{LISTED}Nothing that reads HERALD_MARKER_SECRET is checked, as it is not set here; herald doctor --online reads every secret.\n"
            )
        )
    );
    let d1 = setup(&CONFIG.replace("kind = \"git-branch\"", "kind = \"d1\""));
    assert_eq!(
        doctored(&d1, &["doctor"]),
        (
            STOPPED,
            format!(
                "{READS}{DERIVED}store.kind: keeping records in d1 cannot be served: this herald keeps records in sqlite, postgres, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers, actions-cache or repo-variables; set [store] kind to one of them. The serverless layer is the first that serves it.
"
            )
        )
    );
}

#[test]
fn doctor_names_a_pin_the_actions_cache_keeps_only_when_told() {
    let pinned = |keeps: &str| {
        let config = CONFIG
            .replace(
                "kind = \"git-branch\"",
                &format!("kind = \"actions-cache\"\n{keeps}"),
            )
            .replace(
                "template = \"release\"\n",
                "template = \"release\"\npin = \"store\"\n",
            );
        doctored(&setup(&config), &["doctor"])
    };
    assert_eq!(
        pinned(""),
        (
            STOPPED,
            format!(
                "{READS}{DERIVED}{REFS}routes[0].pin: a pin the store remembers cannot be served: the actions-cache store keeps no pins; add \"pins\" to its keeps, or set pin = \"markers\".
"
            )
        )
    );
    assert_eq!(
        pinned("keeps = [\"pins\"]"),
        (DONE, format!("{READS}{DERIVED}{REFS}"))
    );
}

#[test]
fn doctor_names_what_the_markers_store_cannot_serve() {
    let gaps = |config: &str| {
        let doctored = herald(&setup(config), &World::default(), &["doctor"]);
        assert_eq!(doctored.code, STOPPED, "{}", doctored.err);
        assert_eq!(
            doctored
                .out
                .lines()
                .filter(|line| line.starts_with("The markers store has no compare-and-set"))
                .count(),
            1
        );
        doctored
            .out
            .lines()
            .filter(|line| line.contains("cannot be served"))
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>()
    };
    let markers = CONFIG.replace(
        "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }",
        MARKERS,
    );
    assert_eq!(
        gaps(&markers.replace(
            "template = \"release\"\n",
            "template = \"release\"\npin = \"store\"\n"
        )),
        [
            "routes[0].pin: a pin the store remembers cannot be served: the markers store keeps no pins; set pin = \"markers\"."
        ]
    );
    let hooked = markers.replace(
        "token = { secret = \"HERALD_DISCORD_TOKEN\" }",
        "webhook = { secret = \"HERALD_DISCORD_WEBHOOK\" }",
    );
    assert_eq!(
        gaps(&hooked),
        [
            "routes[0].destination: sending each announcement once cannot be served: the markers store reads announcements back from their posts, and a webhook cannot read back its posts; post through a bot to a text or announcement channel, or choose a store that keeps records."
        ]
    );
    let forum = markers.replace(
        "channel = \"1566200000000000100\"",
        "channel = \"1566200000000000100\"\nforum = true",
    );
    assert_eq!(
        gaps(&forum),
        [
            "routes[0].destination: sending each announcement once cannot be served: the markers store reads announcements back from their posts, and a forum's posts are not read back; post through a bot to a text or announcement channel, or choose a store that keeps records."
        ]
    );
}

#[test]
fn doctor_permissions_prints_what_the_config_needs_and_no_value_of_its_environment() {
    let config = setup(CONFIG);
    let run = herald(&config, &World::default(), &["doctor", "--permissions"]);
    assert_eq!(run.code, DONE, "{}", run.err);
    assert!(
        run.out
            .starts_with("What this config needs at each platform (ADR-0100):"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains("\nThe destination discord (discord):\n"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains("\nThe source cli (github):\n"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains("  holds the credential `token`\n"),
        "{}",
        run.out
    );
    assert!(
        run.out.contains(
            "\nThe store (git-branch):\n  - keep each record as a file on the branch, and make the branch where it is missing: Contents: write, or a classic token's `repo`\n"
        ),
        "{}",
        run.out
    );
    for held in ["GITHUB_TOKEN", "HERALD_DISCORD_TOKEN", "HERALD_STORE_KEY"] {
        assert!(!run.out.contains(config.vars[held].as_str()));
    }
    let mistaken = herald(
        &setup("version = 2\n"),
        &World::default(),
        &["doctor", "--permissions"],
    );
    assert_eq!(mistaken.code, MISTAKEN);
    assert!(mistaken.out.is_empty(), "{}", mistaken.out);
    assert!(
        mistaken
            .err
            .contains("version: this herald reads version 1"),
        "{}",
        mistaken.err
    );
    let unparsed = herald(
        &setup("version = [\n"),
        &World::default(),
        &["doctor", "--permissions"],
    );
    assert_eq!(unparsed.code, MISTAKEN);
    assert!(unparsed.out.is_empty(), "{}", unparsed.out);
    assert!(unparsed.err.contains("herald.toml"), "{}", unparsed.err);
}

#[test]
fn herald_s_own_config_has_nothing_the_release_s_doctor_stops_at() {
    let own = setup(include_str!("../../../../herald.toml"));
    let (code, said) = doctored(&own, &["doctor"]);
    assert_eq!(code, DONE, "{said}");
}

#[test]
fn doctor_permissions_for_actions_prints_the_job_s_permissions_block() {
    let asked = ["doctor", "--permissions", "--for", "actions"];
    let config = setup(CONFIG);
    let run = herald(&config, &World::default(), &asked);
    assert_eq!(run.code, DONE, "{}", run.err);
    assert!(
        run.out.starts_with(
            "The `permissions:` a GitHub Actions job running this config grants its own token, GITHUB_TOKEN (ADR-0100):\n\npermissions:\n  contents: write # the checkout of the config, the store\n\nEach entry reaches"
        ),
        "{}",
        run.out
    );
    let held = setup(&CONFIG.replace(
        "repository = \"cli/cli\"",
        "repository = \"cli/cli\"\ntoken = { secret = \"GITHUB_TOKEN\" }",
    ));
    let run = herald(&held, &World::default(), &asked);
    assert_eq!(run.code, DONE, "{}", run.err);
    assert!(
        run.out.contains(
            "\n  contents: write # the checkout of the config, source `cli`, the store\n"
        ),
        "{}",
        run.out
    );
    assert!(
        run.out.contains(
            "\nGitHub's pages name no entry for these:\n  - source `cli`, read the repository, each member's, and its tags: "
        ),
        "{}",
        run.out
    );
    let unasked = herald(&config, &World::default(), &["doctor", "--for", "actions"]);
    assert_ne!(unasked.code, DONE);
    assert!(unasked.err.contains("--permissions"), "{}", unasked.err);
}

#[test]
fn doctor_names_an_owner_wide_read_a_job_s_own_token_cannot_make_and_an_app_for_it() {
    let owned = setup(&CONFIG.replace(
        "repository = \"cli/cli\"",
        "owner = \"cli\"\ntoken = { secret = \"GITHUB_TOKEN\" }",
    ));
    let (_, out) = doctored(&owned, &["doctor"]);
    assert!(
        out.contains(
            "source `cli` reads with GITHUB_TOKEN, and a GitHub Actions job's own token cannot list the owner's repositories: GitHub limits a job's token's permissions to the repository that contains the workflow"
        ),
        "{out}"
    );
    assert!(
        out.contains(
            "Give the source a GitHub App to read as, `app` naming a `[github_apps.<name>]` table"
        ),
        "{out}"
    );
    let (_, repository) = doctored(&setup(CONFIG), &["doctor"]);
    assert!(
        !repository.contains("job's own token cannot"),
        "{repository}"
    );
}
