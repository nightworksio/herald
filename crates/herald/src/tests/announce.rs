use std::collections::BTreeMap;

use herald_core::{RouteId, Step};
use herald_flows::{Announced, Outcome, Stop};

use super::world::*;
use crate::*;
use herald_compose::told::{report, steps};

#[test]
fn a_run_takes_its_leases_in_the_ci_job_it_runs_in() {
    let vars = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    };
    let github = vars(&[("GITHUB_RUN_ID", "7"), ("GITHUB_RUN_ATTEMPT", "2")]);
    assert_eq!(place(&github), "github/7/2");
    let gitlab = vars(&[("CI_PIPELINE_ID", "11"), ("CI_JOB_ID", "12")]);
    assert_eq!(place(&gitlab), "gitlab/11/12");
    assert_eq!(place(&vars(&[("GITHUB_RUN_ID", "7")])), "local");
    assert_eq!(
        place(&vars(&[
            ("GITHUB_RUN_ID", "7"),
            ("GITHUB_RUN_ATTEMPT", "0")
        ])),
        "local"
    );
    assert_eq!(
        place(&vars(&[("GITHUB_RUN_ID", ""), ("GITHUB_RUN_ATTEMPT", "1")])),
        "local"
    );
}

#[test]
fn a_published_release_is_announced_once_and_kept_on_the_state_branch() {
    let setup = setup(CONFIG);
    let world = World::default();
    world.state.lock().unwrap().discord.push((
        "/channels/1566200000000000100/messages".to_owned(),
        200,
        r#"{"id":"1"}"#.to_owned(),
    ));
    let first = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(
        (first.code, first.out.as_str(), first.err.as_str()),
        (DONE, "releases: announced (post)\n", "")
    );
    assert!(!world.state.lock().unwrap().branch.0.files().is_empty());
    let again = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(again.out, "releases: already announced; nothing sent\n");
}

#[test]
fn a_route_holding_a_value_still_to_fill_is_left_out_of_the_run_and_said_so() {
    let setup = setup(&CONFIG.replace(
        "channel = \"1566200000000000100\"",
        "channel = \"<the releases channel's id>\"",
    ));
    let run = herald(&setup, &World::default(), &ANNOUNCE);
    assert_ne!(run.code, MISTAKEN, "{}", run.err);
    assert!(
        run.out.contains("routes[0].channel is still to fill: \"<the releases channel's id>\"; the route releases runs once it is.\n"),
        "{}",
        run.out
    );
    assert!(!run.out.contains("announced"), "{}", run.out);
}

#[test]
fn a_refusal_stops_the_run_and_says_what_remains() {
    let setup = setup(CONFIG);
    let world = World::default();
    world.state.lock().unwrap().discord.push((
        "/channels/1566200000000000100/messages".to_owned(),
        403,
        r#"{"code":50013,"message":"Missing Permissions"}"#.to_owned(),
    ));
    let stopped = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(stopped.code, STOPPED);
    assert_eq!(
        stopped.out,
        "releases: stopped: Discord refused it with 403: 50013 Missing Permissions: herald cannot post each announcement without Send Messages in the channel; herald doctor --online names each permission the route lacks; check what herald's credential is allowed to do there. Landed: nothing. The next run sends what remains: post.\n"
    );
}

#[test]
fn a_source_announcing_tags_alone_announces_no_release_from_the_run() {
    let setup = setup(&CONFIG.replace(
        "repository = \"cli/cli\"\n",
        "repository = \"cli/cli\"\nsignals = [\"tag\"]\n",
    ));
    let world = World::default();
    let run = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(
        (run.code, run.out.as_str()),
        (
            DONE,
            "The source announces no releases of the repository; nothing to announce.\n"
        )
    );
}

#[test]
fn an_event_that_is_not_a_published_release_announces_nothing() {
    let mut setup = setup(CONFIG);
    let world = World::default();
    setup
        .vars
        .insert("GITHUB_EVENT_NAME".to_owned(), "push".to_owned());
    let push = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(
        (push.code, push.out.as_str()),
        (
            DONE,
            "The run's event is push, not a release; nothing to announce.\n"
        )
    );
    setup
        .vars
        .insert("GITHUB_EVENT_NAME".to_owned(), "release".to_owned());
    std::fs::write(
        setup.directory.path().join("event.json"),
        EVENT.replace("\"published\"", "\"created\""),
    )
    .unwrap();
    let created = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(
        created.out,
        "The release is not published, or is a draft; nothing to announce.\n"
    );
    std::fs::write(setup.directory.path().join("event.json"), "{}").unwrap();
    let garbled = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(garbled.code, STOPPED);
    assert!(
        garbled
            .err
            .starts_with("GitHub's release event could not be read"),
        "{}",
        garbled.err
    );
}

#[test]
fn a_run_that_cannot_start_says_why() {
    let world = World::default();
    let cases: [(&str, Option<&str>, &str, &str); 7] = [
        (
            "GITHUB_EVENT_NAME",
            None,
            CONFIG,
            "GITHUB_EVENT_NAME is not set; herald reads it from the CI run",
        ),
        (
            "GITHUB_EVENT_PATH",
            Some("/nonexistent/event.json"),
            CONFIG,
            "/nonexistent/event.json could not be read:",
        ),
        (
            "GITHUB_REPOSITORY",
            Some("other/repo"),
            CONFIG,
            "no source in the config names other/repo",
        ),
        (
            "GITHUB_TOKEN",
            None,
            CONFIG,
            "GITHUB_TOKEN is not set; the git-branch store needs a token that may push",
        ),
        ("HERALD_DISCORD_TOKEN", None, CONFIG, "HERALD_DISCORD_TOKEN"),
        (
            "GITHUB_RUN_ID",
            None,
            &CONFIG.replace("kind = \"git-branch\"", "kind = \"deno-kv\""),
            "this herald keeps records in sqlite, postgres, d1, durable-object, dynamodb, git-branch, forgejo-branch, gitlab-branch, markers, actions-cache or repo-variables; set [store] kind to one of them",
        ),
        (
            "GITHUB_RUN_ID",
            None,
            &CONFIG.replace(
                "kind = \"git-branch\"",
                "kind = \"git-branch\"\napi = \"https://unreachable.example\"",
            ),
            "https://unreachable.example cannot be reached",
        ),
    ];
    for (name, value, config, message) in cases {
        let mut setup = setup(config);
        match value {
            Some(value) => setup.vars.insert(name.to_owned(), value.to_owned()),
            None => setup.vars.remove(name),
        };
        let failed = herald(&setup, &world, &ANNOUNCE);
        assert_eq!(failed.code, STOPPED, "{name}: {}", failed.err);
        assert!(failed.err.contains(message), "{name}: {}", failed.err);
    }
}

#[test]
fn a_destination_that_cannot_be_reached_or_a_run_without_ids_still_answers() {
    let config = CONFIG.replace(
        "token = { secret = \"HERALD_DISCORD_TOKEN\" }",
        "token = { secret = \"HERALD_DISCORD_TOKEN\" }\napi = \"https://unreachable.example/api\"",
    );
    let failed = herald(&setup(&config), &World::default(), &ANNOUNCE);
    assert!(
        failed
            .err
            .contains("https://unreachable.example/api cannot be reached"),
        "{}",
        failed.err
    );
    let mut local = setup(CONFIG);
    local.vars.remove("GITHUB_RUN_ID");
    let world = World::default();
    world.state.lock().unwrap().discord.push((
        "/channels/1566200000000000100/messages".to_owned(),
        200,
        r#"{"id":"1"}"#.to_owned(),
    ));
    assert_eq!(herald(&local, &world, &ANNOUNCE).code, DONE);
}

#[test]
fn a_config_that_cannot_be_read_or_has_mistakes_is_reported() {
    let world = World::default();
    let mistaken = herald(&setup("version = 2\n"), &world, &["doctor"]);
    assert_eq!(mistaken.code, MISTAKEN);
    assert!(
        mistaken
            .err
            .contains("version: this herald reads version 1"),
        "{}",
        mistaken.err
    );
    let args = [
        "herald".to_owned(),
        "--config".to_owned(),
        "/nonexistent/herald.toml".to_owned(),
        "doctor".to_owned(),
    ];
    let mut err = Vec::new();
    let missing = pollster::block_on(crate::run(
        &args,
        &BTreeMap::new(),
        &Connector::new(&|_, _| Ok(Connection::new(world.clone())), &|_, _| {
            Ok(Connection::new(world.clone()))
        }),
        &mut Vec::new(),
        &mut err,
    ));
    assert_eq!(missing, MISTAKEN);
    assert!(
        String::from_utf8(err)
            .unwrap()
            .starts_with("/nonexistent/herald.toml could not be read")
    );
}

#[test]
fn a_template_file_that_cannot_be_read_and_a_store_token_of_its_own_are_named() {
    let world = World::default();
    let missing = herald(
        &setup(&CONFIG.replace("body.md", "missing.md")),
        &world,
        &["doctor"],
    );
    assert_eq!(missing.code, MISTAKEN);
    assert!(
        missing.err.contains("missing.md could not be read"),
        "{}",
        missing.err
    );
    let tokened = CONFIG.replace(
        "kind = \"git-branch\"",
        "kind = \"git-branch\"\ntoken = { secret = \"STATE_TOKEN\" }",
    );
    let unset = herald(&setup(&tokened), &world, &ANNOUNCE);
    assert!(
        unset.err.contains("STATE_TOKEN is not set"),
        "{}",
        unset.err
    );
}

#[test]
fn usage_mistakes_and_help_answer_as_clap_does() {
    let world = World::default();
    let setup = setup(CONFIG);
    let unknown = herald(&setup, &world, &["fly"]);
    assert_eq!(unknown.code, 2);
    assert!(
        unknown.err.contains("unrecognized subcommand"),
        "{}",
        unknown.err
    );
    let help = herald(&setup, &world, &["--help"]);
    assert_eq!(help.code, 0);
    assert!(help.out.contains("Announce what happened"), "{}", help.out);
}

#[test]
fn every_outcome_and_step_reads_as_a_line() {
    let announced = |outcome| Announced {
        route: RouteId::new("r"),
        outcome,
    };
    let until: jiff::Timestamp = NOON.parse().unwrap();
    assert_eq!(
        report(&announced(Outcome::Held {
            by: "github/1/1".to_owned(),
            until
        })),
        "r: run github/1/1 holds it until 2026-10-31T12:00:00Z; nothing sent by this run"
    );
    assert_eq!(
        report(&announced(Outcome::Stopped {
            landed: vec![Step::Post, Step::Chunk(1)],
            remaining: Vec::new(),
            reason: Stop::RetryAfter(jiff::SignedDuration::from_secs(90)),
        })),
        "r: stopped: the destination asked to wait 1m 30s. Landed: post, chunk 1. The next run sends what remains: nothing."
    );
    for reason in [
        Stop::Unreachable("u".to_owned()),
        Stop::Store("s".to_owned()),
        Stop::Template("t".to_owned()),
        Stop::Marker("m".to_owned()),
        Stop::Proof("p".to_owned()),
    ] {
        let line = report(&announced(Outcome::Stopped {
            landed: Vec::new(),
            remaining: vec![Step::Post],
            reason,
        }))
        .text;
        assert!(line.starts_with("r: stopped: "), "{line}");
    }
    let all = [
        Step::Post,
        Step::Crosspost,
        Step::OpenThread,
        Step::Chunk(2),
        Step::Pin,
        Step::Unpin,
        Step::Deliver("https://a.example/inbox".to_owned()),
    ];
    assert_eq!(
        steps(&all),
        "post, crosspost, thread, chunk 2, pin, unpin, delivery to https://a.example/inbox"
    );
}

#[test]
fn a_warning_on_actions_stays_one_workflow_command() {
    let mut setup = setup(
        &CONFIG
            .replace(
                "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }",
                MARKERS,
            )
            .replace(
                "template = \"release\"\n",
                "template = \"release\"\npin = \"store\"\n",
            ),
    );
    setup
        .vars
        .insert("GITHUB_ACTIONS".to_owned(), "true".to_owned());
    setup.vars.insert(
        "GITHUB_EVENT_NAME".to_owned(),
        "push\n::error::forged".to_owned(),
    );
    let warned = herald(&setup, &World::default(), &ANNOUNCE);
    assert_eq!(
        warned
            .out
            .lines()
            .filter(|line| line.starts_with("::") && !line.starts_with("::add-mask::"))
            .count(),
        1,
        "{}",
        warned.out
    );
    assert!(
        warned
            .out
            .contains("The run's event is push\\n::error::forged, not a release"),
        "{}",
        warned.out
    );
}

#[test]
fn a_release_named_by_its_tag_is_announced_in_place_of_the_run_s_event() {
    let mut evented = setup(CONFIG);
    evented
        .vars
        .insert("GITHUB_EVENT_NAME".to_owned(), "push".to_owned());
    let world = World::default();
    with_release(&world, 200, false);
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        )],
    );
    let released = ["announce", "--from", "github", "--release", "v1"];
    let announced = herald(&evented, &world, &released);
    assert_eq!(
        (
            announced.code,
            announced.out.as_str(),
            announced.err.as_str()
        ),
        (DONE, "releases: announced (post)\n", "")
    );
    let drafted = World::default();
    with_release(&drafted, 200, true);
    assert_eq!(
        herald(&evented, &drafted, &released).out,
        "The release v1 is a draft; nothing to announce.\n"
    );
    let missing = World::default();
    with_release(&missing, 404, false);
    assert_eq!(
        herald(&evented, &missing, &released).err,
        "GitHub's release was answered with 404; check the names and ids the config gives\n"
    );
    let limited = World::default();
    with_release(&limited, 429, false);
    assert_eq!(
        herald(&evented, &limited, &released).err,
        "GitHub's release could not be read: the forge's rate limit was reached; it did not say when the limit resets\n"
    );
    let tokened = setup(&CONFIG.replace(
        "repository = \"cli/cli\"",
        "repository = \"cli/cli\"\ntoken = { secret = \"CLI_TOKEN\" }",
    ));
    assert_eq!(
        herald(&tokened, &World::default(), &released).err,
        "CLI_TOKEN is not set; the source names it\n"
    );
}

#[test]
fn on_actions_every_secret_is_masked_before_anything_is_printed() {
    let mut setup = setup(CONFIG);
    setup
        .vars
        .insert("GITHUB_ACTIONS".to_owned(), "true".to_owned());
    setup.vars.insert(
        "HERALD_DISCORD_TOKEN".to_owned(),
        "first line\nsecond 100%".to_owned(),
    );
    setup
        .vars
        .insert("GITHUB_EVENT_NAME".to_owned(), "push".to_owned());
    let masked = herald(&setup, &World::default(), &ANNOUNCE);
    assert_eq!(
        masked.out,
        [
            "::add-mask::github-token",
            "::add-mask::first line%0Asecond 100%25",
            "::add-mask::first line",
            "::add-mask::second 100%25",
            "::add-mask::store-key",
            "The run's event is push, not a release; nothing to announce.",
            "",
        ]
        .join("\n")
    );
    setup.vars.remove("GITHUB_ACTIONS");
    let local = herald(&setup, &World::default(), &ANNOUNCE);
    assert!(!local.out.contains("add-mask"), "{}", local.out);
}

fn runner_read(data: &str) -> String {
    data.replace("%0D", "\r")
        .replace("%0A", "\n")
        .replace("%25", "%")
}

#[test]
fn on_actions_each_secret_is_masked_as_the_exact_value_the_runner_reads_back() {
    let cases: [(&str, char, &[&str]); 7] = [
        ("tab\tand\u{1b}escape", '\t', &[]),
        ("zero\u{200b}width", '\u{200b}', &[]),
        ("byte\u{feff}order", '\u{feff}', &[]),
        ("soft\u{ad}hyphen", '\u{ad}', &[]),
        ("right\u{202e}to-left", '\u{202e}', &[]),
        ("tag\u{e0041}character", '\u{e0041}', &[]),
        (
            "100% \r carriage\nline %0A literal",
            '\r',
            &["100% ", " carriage", "line %0A literal"],
        ),
    ];
    for (value, dropped, lines) in cases {
        let mut setup = setup(CONFIG);
        setup
            .vars
            .insert("GITHUB_ACTIONS".to_owned(), "true".to_owned());
        setup
            .vars
            .insert("HERALD_DISCORD_TOKEN".to_owned(), value.to_owned());
        setup
            .vars
            .insert("GITHUB_EVENT_NAME".to_owned(), "push".to_owned());
        let run = herald(&setup, &World::default(), &ANNOUNCE);
        let mut read: Vec<String> = run
            .out
            .split(['\r', '\n'])
            .filter_map(|line| line.strip_prefix("::add-mask::"))
            .map(runner_read)
            .filter(|data| !["github-token", "store-key"].contains(&data.as_str()))
            .collect();
        read.sort_unstable();
        let mut meant: Vec<&str> = std::iter::once(value)
            .chain(lines.iter().copied())
            .collect();
        meant.sort_unstable();
        assert_eq!(read, meant, "{value:?}");
        let mut said = Vec::new();
        crate::output::say(&mut said, value);
        let said = String::from_utf8(said).unwrap();
        assert!(!said.trim_end_matches('\n').contains(dropped), "{said:?}");
    }
}

/// `world`'s forge answering for the tag `v1`, a lightweight one with no
/// Release.
fn with_tag(world: &World) {
    forge(world, (200, &[]));
    let mut state = world.state.lock().unwrap();
    for (path, status, body) in [
        (
            "/repos/cli/cli/releases/tags/v1",
            404,
            r#"{"message":"Not Found"}"#,
        ),
        (
            "/repos/cli/cli",
            200,
            r#"{"id":212613049,"name":"cli","visibility":"public","full_name": "cli/cli", "html_url":"https://github.com/cli/cli"}"#,
        ),
        (
            "/repos/cli/cli/git/ref/tags/v1",
            200,
            r#"{"object":{"type":"commit","sha":"cccccccccccccccccccccccccccccccccccccccc"}}"#,
        ),
        (
            "/repos/cli/cli/git/commits/cccccccccccccccccccccccccccccccccccccccc",
            200,
            r#"{"committer":{"date":"2026-11-15T12:00:00Z"}}"#,
        ),
    ] {
        state
            .forge
            .insert(path.to_owned(), (status, body.to_owned()));
    }
}

#[test]
fn a_held_tag_of_a_private_repository_is_named_only_where_the_output_is_said_private() {
    let private = |world: &World| {
        with_tag(world);
        world.state.lock().unwrap().forge.insert(
            "/repos/cli/cli".to_owned(),
            (
                200,
                r#"{"id":212613049,"name":"cli","visibility":"private","full_name": "cli/cli", "html_url":"https://github.com/cli/cli"}"#
                    .to_owned(),
            ),
        );
    };
    let held = signalled("signals = [\"release\", \"tag\"]\n");
    let world = World::default();
    private(&world);
    let withheld = herald(&held, &world, &ANNOUNCE);
    assert_eq!(withheld.code, DONE, "{}", withheld.err);
    assert!(
        withheld
            .out
            .starts_with("The tag (private) is held for its Release until "),
        "{}",
        withheld.out
    );
    assert!(!withheld.out.contains("v1"), "{}", withheld.out);
    let configured = signalled("signals = [\"release\", \"tag\"]\n");
    let path = configured.directory.path().join("herald.toml");
    let config = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("{config}[cli]\nprivate = true\n")).unwrap();
    for (setup, args) in [
        (&held, &["announce", "--from", "github", "--private"][..]),
        (&configured, &ANNOUNCE[..]),
    ] {
        let world = World::default();
        private(&world);
        let named = herald(setup, &world, args);
        assert!(
            named
                .out
                .starts_with("The tag v1 is held for its Release until "),
            "{}",
            named.out
        );
    }
}

fn signalled(extra: &str) -> Setup {
    let mut setup = setup(&CONFIG.replace(
        "repository = \"cli/cli\"\n",
        &format!("repository = \"cli/cli\"\n{extra}"),
    ));
    setup
        .vars
        .insert("GITHUB_EVENT_NAME".to_owned(), "push".to_owned());
    setup
        .vars
        .insert("GITHUB_REF".to_owned(), "refs/tags/v1".to_owned());
    setup
}

#[test]
fn a_run_pushing_a_tag_with_no_release_announces_the_tag_or_holds_it() {
    let first = signalled("signals = [\"release\", \"tag\"]\nprefer = \"first\"\n");
    let world = World::default();
    with_tag(&world);
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        )],
    );
    let announced = herald(&first, &world, &ANNOUNCE);
    assert_eq!(
        (
            announced.code,
            announced.out.as_str(),
            announced.err.as_str()
        ),
        (DONE, "releases: announced (post)\n", "")
    );
    let held = signalled("signals = [\"release\", \"tag\"]\n");
    let world = World::default();
    with_tag(&world);
    let waiting = herald(&held, &world, &ANNOUNCE);
    assert_eq!(waiting.code, DONE, "{}", waiting.err);
    assert!(
        waiting
            .out
            .starts_with("The tag v1 is held for its Release until "),
        "{}",
        waiting.out
    );
    let tags = signalled("signals = [\"tag\"]\n");
    let world = World::default();
    with_tag(&world);
    world
        .state
        .lock()
        .unwrap()
        .forge
        .remove("/repos/cli/cli/releases/tags/v1");
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        )],
    );
    let tagged = herald(
        &tags,
        &world,
        &["announce", "--from", "github", "--release", "v1"],
    );
    assert_eq!(tagged.out, "releases: announced (post)\n");
    let untagged = signalled("");
    let world = World::default();
    let pushed = herald(&untagged, &world, &ANNOUNCE);
    assert_eq!(
        pushed.out,
        "The run's event is push, not a release; nothing to announce.\n"
    );
}

#[test]
fn a_published_release_with_no_publication_time_is_refused_and_announces_nothing() {
    let world = World::default();
    with_release(&world, 200, false);
    {
        let mut state = world.state.lock().unwrap();
        let (_, body) = state
            .forge
            .get_mut("/repos/cli/cli/releases/tags/v1")
            .unwrap();
        *body = body.replace("\"2026-10-31T12:00:00Z\"", "null");
    }
    let refused = herald(
        &signalled(""),
        &world,
        &["announce", "--from", "github", "--release", "v1"],
    );
    assert_ne!(refused.code, DONE);
    assert!(
        refused
            .err
            .contains("a published release has no publication time"),
        "{}",
        refused.err
    );
}

#[test]
fn a_tag_whose_held_record_cannot_be_read_stops_the_run_and_one_unread_says_why() {
    let held = signalled("signals = [\"release\", \"tag\"]\n");
    let world = World::default();
    with_tag(&world);
    assert_eq!(herald(&held, &world, &ANNOUNCE).code, DONE);
    let pending = {
        let state = world.state.lock().unwrap();
        state
            .branch
            .0
            .files()
            .into_keys()
            .find(|file| file.starts_with("_pending/"))
            .unwrap()
            .replace('%', "%25")
    };
    world.state.lock().unwrap().forge.insert(
        format!("/repos/cli/cli/contents/{pending}?ref=herald-state"),
        (500, "{}".to_owned()),
    );
    let stopped = herald(&held, &world, &ANNOUNCE);
    assert_eq!(stopped.code, STOPPED, "{}", stopped.err);
    assert!(
        stopped
            .out
            .starts_with("cli: stopped: the store could not be reached: "),
        "{}",
        stopped.out
    );
    let tags = signalled("signals = [\"tag\"]\n");
    let world = World::default();
    with_tag(&world);
    world.state.lock().unwrap().forge.insert(
        "/repos/cli/cli/git/ref/tags/v1".to_owned(),
        (404, "{}".to_owned()),
    );
    let unread = herald(&tags, &world, &ANNOUNCE);
    assert_ne!(unread.code, DONE);
    assert!(unread.err.contains("tag"), "{}", unread.err);
}

#[test]
fn only_a_push_of_a_tag_names_the_tag_a_run_is_for() {
    let vars = |event: &str, reference: &str| {
        BTreeMap::from([
            ("GITHUB_EVENT_NAME".to_owned(), event.to_owned()),
            ("GITHUB_REF".to_owned(), reference.to_owned()),
        ])
    };
    assert_eq!(
        crate::release::pushed(&vars("push", "refs/tags/v1")).as_deref(),
        Some("v1")
    );
    assert_eq!(
        crate::release::pushed(&vars("release", "refs/tags/v1")),
        None
    );
    assert_eq!(crate::release::pushed(&vars("push", "refs/tags/")), None);
    assert_eq!(
        crate::release::pushed(&vars("push", "refs/heads/main")),
        None
    );
}

#[test]
fn a_pushed_tag_that_is_a_dot_segment_is_never_asked_for() {
    let mut dotted = signalled("signals = [\"release\", \"tag\"]\n");
    dotted
        .vars
        .insert("GITHUB_REF".to_owned(), "refs/tags/..".to_owned());
    let world = World::default();
    let refused = herald(&dotted, &world, &ANNOUNCE);
    assert_ne!(refused.code, DONE);
    assert!(
        refused
            .err
            .contains("GitHub's release could not be read: it names nothing the forge has; check the names and ids the config gives"),
        "{}",
        refused.err
    );
}

#[test]
fn a_run_releases_what_quiet_hours_held_before_it_announces_its_event() {
    let always = "template = \"release\"\nquiet = [{ between = [\"00:00\", \"12:00\"] }, { between = [\"12:00\", \"00:00\"] }]\n";
    let world = World::default();
    world.state.lock().unwrap().discord.push((
        "/channels/1566200000000000100/messages".to_owned(),
        200,
        r#"{"id":"1"}"#.to_owned(),
    ));
    let quiet = herald(
        &setup(&CONFIG.replace("template = \"release\"\n", always)),
        &world,
        &ANNOUNCE,
    );
    assert_eq!(quiet.code, DONE, "{}", quiet.err);
    assert!(
        quiet
            .out
            .starts_with("releases: held for quiet hours until ")
            && quiet.out.ends_with(" UTC; nothing sent yet\n"),
        "{}",
        quiet.out
    );
    let woken = herald(&setup(CONFIG), &world, &ANNOUNCE);
    assert_eq!(
        (woken.code, woken.out.as_str()),
        (
            DONE,
            "cli v2.103.3: releases: announced (post)\nreleases: already announced; nothing sent\n"
        ),
        "{}",
        woken.err
    );
}
