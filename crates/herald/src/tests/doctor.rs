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

/// What `doctor` says of a config with nothing to name, and of a poll's
/// default deadline.
const READS: &str = "herald.toml reads, its names resolve and its templates render.\nA poll takes sources, events and sends for 15m after it starts, as [run] deadline says, and the next poll takes the rest; keep it below the job's or the host's own timeout.\n";

/// What `doctor` says of the Actions cache.
const REFS: &str = "The Actions cache keeps what a run saves for runs on its ref, every run restoring what a run on the default branch saved, and drops what no run reads for a week: herald saves its records only from a run on the default branch, and a run on a tag, a pull request or another branch reads them and writes none. Announce a release from the default branch: the release's workflow dispatches herald's there.\n";

/// What `doctor` says of the git-branch store.
const LISTED: &str = "Each kind of record is one directory on the branch, listed in one answer of GitHub's Git Trees API, which GitHub cuts short past its own limit: a directory that outgrows it can no longer be listed. Keep few records with the store's retention, or choose a database for many.\n";

/// What `doctor` says of markers keyed by a destination's credential, where
/// rotating it `costs`.
fn derived(costs: &str) -> String {
    format!(
        "Each post's markers are keyed by its destination's credential, as no [markers] key is set. Rotating that credential forgets every earlier marker, so {costs}. Set [markers] key = {{ secret = \"HERALD_MARKER_SECRET\" }} to keep them.\n"
    )
}

/// What a derived marker key costs the markers store.
const REPOSTED: &str = "the markers store can post again an announcement made before the rotation";

/// What a derived marker key costs the route `releases` on a store that
/// keeps records, as its destination reads back a step a run stopped in.
const RESUMED: &str = "a step a run stopped in before recording it is taken again on the route releases where a run after the rotation resumes it, as that run looks for the step by its marker";

/// What a derived marker key costs the route `releases` pinning by markers.
const UNPINNED: &str = "the route releases leaves its pin from before the rotation pinned, as pin = \"markers\" finds that pin by its marker";

#[test]
fn doctor_judges_each_host_by_the_store_it_reads() {
    let layered = setup(&format!(
        "{CONFIG}\n[layers.worker.store]\nkind = \"sqlite\"\n"
    ));
    let told = "keeping records in sqlite, which layers.worker.store.kind asks for, cannot be served: this herald keeps records in d1, durable-object, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers or repo-variables; set [layers.worker.store] kind to one of them";
    for host in ["worker", "actions"] {
        let (_, out) = doctored(&layered, &["doctor", "--layer", host]);
        assert!(out.contains(told), "{host}: {out}");
        assert!(
            !out.lines().any(|line| line.starts_with("store.kind: ")),
            "{host}: {out}"
        );
    }
}

#[test]
fn doctor_names_the_stores_each_host_keeps_records_in() {
    let sqlite = setup(&CONFIG.replace("kind = \"git-branch\"", "kind = \"sqlite\""));
    let unserved = |kinds: &str| {
        Some(format!(
            "keeping records in sqlite, which store.kind asks for, cannot be served: this herald keeps records in {kinds}; set [store] kind to one of them. The actions layer is the first that serves it."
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
            .find(|line| line.contains(", which store.kind asks for, "))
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
fn doctor_says_how_long_a_poll_takes_work() {
    let (code, out) = doctored(
        &setup(&format!("{CONFIG}[run]\ndeadline = \"5m\"\n")),
        &["doctor", "--layer", "actions"],
    );
    assert_eq!(code, DONE, "{out}");
    assert_eq!(
        out.lines().nth(1),
        Some(
            "A poll takes sources, events and sends for 5m after it starts, as [run] deadline says, and the next poll takes the rest; keep it below the job's or the host's own timeout."
        )
    );
}

#[test]
fn doctor_names_what_the_config_leaves_to_chance() {
    assert_eq!(
        doctored(&setup(CONFIG), &["doctor", "--layer", "actions"]),
        (DONE, format!("{READS}{}{LISTED}", derived(RESUMED)))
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
    let deno_kv = setup(&CONFIG.replace("kind = \"git-branch\"", "kind = \"deno-kv\""));
    assert_eq!(
        doctored(&deno_kv, &["doctor"]),
        (
            STOPPED,
            format!(
                "{READS}{}The source cli's remembered is 347, the most the deno-kv store keeps in a record, as its options set none; set it to choose, or give a store that keeps more.
[store] activity keeps up to 2000 entries a day, and the deno-kv store keeps at most 65536 bytes in a record, room for about 168 entries; each entry past what a day's record holds is counted, not kept.
keeping records in deno-kv, which store.kind asks for, cannot be served: this herald keeps records in sqlite, postgres, d1, durable-object, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers, actions-cache or repo-variables; set [store] kind to one of them. The serverless layer is the first that serves it.
",
                derived(RESUMED)
            )
        )
    );
}

#[test]
fn doctor_lists_each_value_still_to_fill_and_stops_on_one_where_strict() {
    let unfilled = setup(&CONFIG.replace(
        "channel = \"1566200000000000100\"",
        "channel = \"<the releases channel's id>\"",
    ));
    let line = "routes[0].channel is still to fill: \"<the releases channel's id>\"; the route releases runs once it is.\n";
    assert_eq!(
        doctored(&unfilled, &["doctor"]),
        (DONE, format!("{READS}{}{LISTED}{line}", derived(RESUMED)))
    );
    assert_eq!(doctored(&unfilled, &["doctor", "--strict"]).0, STOPPED);
    assert_eq!(doctored(&setup(CONFIG), &["doctor", "--strict"]).0, DONE);
}

#[test]
fn doctor_names_a_derived_marker_key_only_where_markers_are_read_back() {
    let pinned = setup(&CONFIG.replace(
        "template = \"release\"\n",
        "template = \"release\"\npin = \"markers\"\n",
    ));
    assert_eq!(
        doctored(&pinned, &["doctor", "--layer", "actions"]),
        (
            DONE,
            format!(
                "{READS}{}{LISTED}",
                derived(&format!("{RESUMED}, and {UNPINNED}"))
            )
        )
    );
    let noted = |config: &str| {
        herald(&setup(config), &World::default(), &["doctor"])
            .out
            .split_inclusive('\n')
            .filter(|line| line.starts_with("Each post's markers"))
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>()
    };
    let markers = CONFIG.replace(
        "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }",
        MARKERS,
    );
    assert_eq!(noted(&markers), [derived(REPOSTED)]);
    assert_eq!(
        noted(&markers.replace(
            "template = \"release\"\n",
            "template = \"release\"\npin = \"markers\"\n",
        )),
        [derived(&format!("{REPOSTED}, and {UNPINNED}"))]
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
                "{READS}{}{REFS}a pin the store remembers, which routes[0].pin asks for, cannot be served: the actions-cache store keeps no pins; add \"pins\" to its keeps, or set pin = \"markers\".
",
                derived(RESUMED)
            )
        )
    );
    assert_eq!(
        pinned("keeps = [\"pins\"]"),
        (DONE, format!("{READS}{}{REFS}", derived(RESUMED)))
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
            "a pin the store remembers, which routes[0].pin asks for, cannot be served: the markers store keeps no pins; set pin = \"markers\"."
        ]
    );
    let hooked = markers.replace(
        "token = { secret = \"HERALD_DISCORD_TOKEN\" }",
        "webhook = { secret = \"HERALD_DISCORD_WEBHOOK\" }",
    );
    assert_eq!(
        gaps(&hooked),
        [
            "sending each announcement once, which routes[0].destination asks for, cannot be served: the markers store reads announcements back from their posts, and a webhook cannot read back its posts; post through a bot to a text or announcement channel, or choose a store that keeps records."
        ]
    );
    let forum = markers.replace(
        "channel = \"1566200000000000100\"",
        "channel = \"1566200000000000100\"\nforum = true",
    );
    assert_eq!(
        gaps(&forum),
        [
            "sending each announcement once, which routes[0].destination asks for, cannot be served: the markers store reads announcements back from their posts, and a forum's posts are not read back; post through a bot to a text or announcement channel, or choose a store that keeps records."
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
            "\nThe store (git-branch):\n  - keep each record as a file on the branch, make the branch where it is missing, and rewrite the records an earlier herald kept on it: Contents: write, or a classic token's `repo`\n"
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
