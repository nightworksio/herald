use std::collections::BTreeMap;

use super::init::{asked_where, git, key, untried};
use super::world::*;
use crate::*;

/// The settings of cli/cli that `forge` answers, each path under GitHub's
/// API with its status and body.
fn answering(forge: &[(&str, u16, &str)]) -> World {
    let world = World::default();
    {
        let mut state = world.state.lock().unwrap();
        for (path, status, body) in forge {
            state
                .forge
                .insert((*path).to_owned(), (*status, (*body).to_owned()));
        }
    }
    world
}

/// What `herald doctor --online` prints of the config in a repository
/// whose origin is `url`, `forge` answering, with `vars` changed by
/// `changed`.
fn doctored(
    (config, url): (&str, &str),
    forge: &[(&str, u16, &str)],
    changed: impl FnOnce(&mut BTreeMap<String, String>),
) -> Run {
    let mut setup = setup(config);
    git(setup.directory.path(), url);
    changed(&mut setup.vars);
    herald(&setup, &answering(forge), &["doctor", "--online"])
}

/// What `herald doctor --online` prints of cli/cli's settings, `forge`
/// answering.
fn cli(forge: &[(&str, u16, &str)]) -> Run {
    doctored((CONFIG, "git@github.com:cli/cli.git"), forge, |_| {})
}

const PERMISSIONS: &str = "/repos/cli/cli/actions/permissions";
const SELECTED: &str = "/repos/cli/cli/actions/permissions/selected-actions";
const ORGANIZATION: &str = "/orgs/cli/actions/permissions";
const ORGANIZATION_SELECTED: &str = "/orgs/cli/actions/permissions/selected-actions";

#[test]
fn doctor_says_a_list_naming_herald_in_no_pattern_refuses_it_and_that_pins_are_required() {
    let run = cli(&[
        (
            PERMISSIONS,
            200,
            r#"{"enabled":true,"allowed_actions":"selected","sha_pinning_required":true}"#,
        ),
        (
            SELECTED,
            200,
            r#"{"github_owned_allowed":true,"verified_allowed":false,"patterns_allowed":["actions/*"]}"#,
        ),
    ]);
    assert_eq!(run.code, MISTAKEN, "{}", run.out);
    assert!(run.out.contains("cli/cli's Actions settings refuse nightworksio/herald: their list names it in no pattern, so a workflow naming it fails at its start; allow it in the repository's or its organization's Actions settings, as with the pattern nightworksio/herald@*.\n"), "{}", run.out);
    assert!(run.out.contains("cli/cli's Actions settings require every action pinned by its full commit id, so a workflow names nightworksio/herald by its commit, as herald init writes it.\n"), "{}", run.out);
}

#[test]
fn doctor_says_what_each_policy_of_the_repository_says_of_herald() {
    let selected = r#"{"enabled":true,"allowed_actions":"selected"}"#;
    for (forge, said) in [
        (
            vec![
                (PERMISSIONS, 200, selected),
                (
                    SELECTED,
                    200,
                    r#"{"patterns_allowed":["nightworksio/herald@*"]}"#,
                ),
            ],
            "cli/cli's Actions settings allow nightworksio/herald.\n",
        ),
        (
            vec![(
                PERMISSIONS,
                200,
                r#"{"enabled":true,"allowed_actions":"all"}"#,
            )],
            "cli/cli's Actions settings allow nightworksio/herald.\n",
        ),
        (
            vec![(PERMISSIONS, 200, r#"{"enabled":false}"#)],
            "GitHub Actions is off for cli/cli, so no workflow runs there; turn it on in the repository's Actions settings.\n",
        ),
        (
            vec![(
                PERMISSIONS,
                200,
                r#"{"enabled":true,"allowed_actions":"local_only"}"#,
            )],
            "cli/cli's Actions settings refuse nightworksio/herald: they allow only the actions of cli and its enterprise, so",
        ),
        (
            vec![(PERMISSIONS, 200, selected), (SELECTED, 404, "{}")],
            "Whether cli/cli's Actions settings allow nightworksio/herald is unknown: their list of allowed actions could not be read: GitHub answered 404: the token may not read them, which takes a classic token's repo scope.\n",
        ),
        (
            vec![(
                PERMISSIONS,
                200,
                r#"{"enabled":true,"allowed_actions":"enterprise"}"#,
            )],
            "is unknown: GitHub names their allowed actions enterprise, which herald does not judge.\n",
        ),
        (
            vec![(PERMISSIONS, 200, r#"{"enabled":true}"#)],
            "is unknown: GitHub names their allowed actions not at all, which herald does not judge.\n",
        ),
        (
            vec![(PERMISSIONS, 200, "[]")],
            "Whether cli/cli's Actions settings let a workflow run nightworksio/herald is unknown: they could not be read, as GitHub's answer could not be read: the Actions settings could not be read: the forge's answer is not the JSON it should be.\n",
        ),
        (
            vec![(PERMISSIONS, 401, r#"{"message":"Bad credentials"}"#)],
            "they could not be read, as GitHub answered 401: the token may not read them, which takes a classic token's repo scope.\n",
        ),
    ] {
        let run = cli(&forge);
        assert!(run.out.contains(said), "{said}\n{}", run.out);
    }
}

#[test]
fn doctor_says_the_organization_s_settings_where_the_repository_s_cannot_be_read() {
    let unread = "Whether cli/cli's Actions settings let a workflow run nightworksio/herald is unknown: they could not be read, as GitHub answered 403: the token may not read them, which takes a classic token's repo scope";
    for (forge, said) in [
        (
            vec![(
                ORGANIZATION,
                200,
                r#"{"enabled_repositories":"all","allowed_actions":"all"}"#,
            )],
            "; its organization cli's settings allow nightworksio/herald, and the repository's own settings decide.\n",
        ),
        (
            vec![(ORGANIZATION, 200, r#"{"enabled_repositories":"none"}"#)],
            "; its organization cli's settings turn GitHub Actions off for every repository, and the repository's own settings decide.\n",
        ),
        (
            vec![
                (
                    ORGANIZATION,
                    200,
                    r#"{"enabled_repositories":"selected","allowed_actions":"selected"}"#,
                ),
                (
                    ORGANIZATION_SELECTED,
                    200,
                    r#"{"patterns_allowed":["actions/*"]}"#,
                ),
            ],
            "; its organization cli's settings refuse nightworksio/herald, as their list names it in no pattern, and",
        ),
        (
            vec![
                (
                    ORGANIZATION,
                    200,
                    r#"{"enabled_repositories":"all","allowed_actions":"selected"}"#,
                ),
                (
                    ORGANIZATION_SELECTED,
                    200,
                    r#"{"patterns_allowed":["nightworksio/herald@v1"]}"#,
                ),
            ],
            "; its organization cli's settings leave nightworksio/herald unknown, as their list names it only in",
        ),
        (
            vec![
                (
                    ORGANIZATION,
                    200,
                    r#"{"enabled_repositories":"all","allowed_actions":"selected"}"#,
                ),
                (ORGANIZATION_SELECTED, 403, "{}"),
            ],
            "; its organization cli's settings leave nightworksio/herald unknown, as their list of allowed actions could not be read: GitHub answered 403: the token may not read them, which takes a classic token's admin:org scope, and",
        ),
        (
            vec![(
                ORGANIZATION,
                200,
                r#"{"enabled_repositories":"all","allowed_actions":"local_only"}"#,
            )],
            "; its organization cli's settings refuse nightworksio/herald, as they allow only the actions of cli and its enterprise, and",
        ),
        (Vec::new(), ".\n"),
    ] {
        let mut forge = forge;
        forge.push((PERMISSIONS, 403, "{}"));
        let run = cli(&forge);
        assert!(
            run.out.contains(&format!("{unread}{said}")),
            "{said}\n{}",
            run.out
        );
    }
    let failing = cli(&[(PERMISSIONS, 502, "{}")]);
    assert!(
        failing
            .out
            .contains("they could not be read, as GitHub answered 502.\n"),
        "{}",
        failing.out
    );
}

#[test]
fn doctor_says_settings_github_does_not_answer_could_not_be_read() {
    let setup = setup(CONFIG);
    git(setup.directory.path(), "git@github.com:cli/cli.git");
    let world = answering(&[]);
    world
        .state
        .lock()
        .unwrap()
        .unanswered
        .push(PERMISSIONS.to_owned());
    let run = herald(&setup, &world, &["doctor", "--online"]);
    assert!(
        run.out.contains("Whether cli/cli's Actions settings let a workflow run nightworksio/herald is unknown: they could not be read, as GitHub could not be asked: https://elsewhere.example did not answer in time: no answer is scripted"),
        "{}",
        run.out
    );
}

#[test]
fn doctor_reads_no_settings_in_a_workflow_s_run_nor_off_github_and_names_a_missing_token() {
    let forge = [(
        PERMISSIONS,
        200,
        r#"{"enabled":true,"allowed_actions":"all"}"#,
    )];
    let in_a_run = doctored((CONFIG, "git@github.com:cli/cli.git"), &forge, |vars| {
        vars.insert("GITHUB_ACTIONS".to_owned(), "true".to_owned());
    });
    assert!(
        !in_a_run.out.contains("Actions settings"),
        "{}",
        in_a_run.out
    );
    let gitlab = doctored((CONFIG, "git@gitlab.com:cli/cli.git"), &forge, |_| {});
    assert!(!gitlab.out.contains("Actions settings"), "{}", gitlab.out);
    let tokenless = doctored((CONFIG, "git@github.com:cli/cli.git"), &forge, |vars| {
        vars.remove("GITHUB_TOKEN");
    });
    assert!(tokenless.out.contains("Whether cli/cli's Actions settings let a workflow run nightworksio/herald is unknown: GITHUB_TOKEN is not set; set it to a token that may read them, a classic token's repo scope, and run herald doctor --online.\n"), "{}", tokenless.out);
    let nested = doctored(
        (CONFIG, "https://github.com/cli/sub/cli.git"),
        &forge,
        |_| {},
    );
    assert!(nested.out.contains("Whether cli/sub/cli's Actions settings let a workflow run nightworksio/herald is unknown: GitHub names a repository as owner/name.\n"), "{}", nested.out);
}

#[test]
fn doctor_reads_a_github_enterprise_server_s_settings_at_the_api_its_source_reads() {
    let at = |host: &str| {
        CONFIG.replace(
            "repository = \"cli/cli\"\n",
            &format!("repository = \"cli/cli\"\napi = \"https://{host}/api/v3\"\n"),
        )
    };
    let server = doctored(
        (&at("ghe.example"), "git@ghe.example:cli/cli.git"),
        &[(
            "/v3/repos/cli/cli/actions/permissions",
            200,
            r#"{"enabled":true,"allowed_actions":"all"}"#,
        )],
        |_| {},
    );
    assert!(
        server
            .out
            .contains("cli/cli's Actions settings allow nightworksio/herald.\n"),
        "{}",
        server.out
    );
    let local = doctored(
        (&at("ghe.example"), "git@ghe.example:cli/cli.git"),
        &[(
            "/v3/repos/cli/cli/actions/permissions",
            200,
            r#"{"enabled":true,"allowed_actions":"local_only"}"#,
        )],
        |_| {},
    );
    assert!(local.out.contains("Whether cli/cli's Actions settings allow nightworksio/herald is unknown: they allow only the actions of cli and its enterprise, and whether nightworksio/herald is held there is not read.\n"), "{}", local.out);
    let unreached = doctored(
        (
            &at("unreachable.example"),
            "git@unreachable.example:cli/cli.git",
        ),
        &[],
        |_| {},
    );
    assert!(unreached.out.contains("Whether cli/cli's Actions settings let a workflow run nightworksio/herald is unknown: https://unreachable.example/api/v3 may not be reached: "), "{}", unreached.out);
    let elsewhere = doctored((CONFIG, "git@forge.example:cli/cli.git"), &[], |_| {});
    assert!(
        !elsewhere.out.contains("Actions settings"),
        "{}",
        elsewhere.out
    );
}

#[test]
fn doctor_asks_nothing_with_a_token_no_header_carries_and_does_not_show_it() {
    let run = doctored((CONFIG, "git@github.com:cli/cli.git"), &[], |vars| {
        vars.insert("GITHUB_TOKEN".to_owned(), "canary\ntoken".to_owned());
    });
    assert!(run.out.contains("Whether cli/cli's Actions settings let a workflow run nightworksio/herald is unknown: GitHub is not asked: the Actions settings could not be read: the credential is empty, or holds a character its header cannot carry as it is written.\n"), "{}", run.out);
    assert!(!run.out.contains("canary"), "{}", run.out);
}

/// What a first run on owner/app at `url` writing a GitHub workflow
/// prints, given `more` flags, with `vars` and `forge` answering, and the
/// requests it sent.
fn first_run_at(
    (url, more): (&str, &[&str]),
    vars: &BTreeMap<String, String>,
    forge: &[(&str, u16, &str)],
) -> (String, Vec<String>) {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), url);
    let world = answering(forge);
    let reaching = |_: herald_ports::Base<'_>, _: &herald_ports::Outbound| {
        Ok(crate::Connection::new(world.clone()))
    };
    let waiting = |_: &str, _: &herald_ports::Outbound| Err(String::new());
    let trying = crate::init::Trying {
        vars,
        connect: &crate::Connector::new(&reaching, &waiting),
        unechoed: None,
    };
    let commit = "0a".repeat(20);
    let mut args = vec!["--chat", "slack", "--action", commit.as_str(), "--yes"];
    args.extend(more);
    let (done, out) = asked_where(directory.path(), &args, "", (Some(key()), &trying));
    assert_eq!(done, Ok(DONE), "{out}");
    let seen = world.state.lock().unwrap().seen.clone();
    (out, seen)
}

/// What a first run on owner/app writing a GitHub workflow prints, with
/// `vars` and `forge` answering, or printing alone where `print`.
fn first_run(vars: &BTreeMap<String, String>, forge: &[(&str, u16, &str)], print: bool) -> String {
    let more: &[&str] = if print { &["--print"] } else { &[] };
    first_run_at(("git@github.com:owner/app.git", more), vars, forge).0
}

#[test]
fn a_first_run_says_what_the_repository_s_settings_say_of_its_workflow_s_actions() {
    let commit = "0a".repeat(20);
    let vars = BTreeMap::from([("GITHUB_TOKEN".to_owned(), "token".to_owned())]);
    let forge = [
        (
            "/repos/owner/app/actions/permissions",
            200,
            r#"{"enabled":true,"allowed_actions":"selected"}"#,
        ),
        (
            "/repos/owner/app/actions/permissions/selected-actions",
            200,
            r#"{"github_owned_allowed":true,"patterns_allowed":["nightworksio/herald@*"]}"#,
        ),
    ];
    let out = first_run(&vars, &forge, false);
    assert!(
        out.contains(&format!(
            "owner/app's Actions settings allow nightworksio/herald@{commit} and actions/checkout@"
        )),
        "{out}"
    );
    let unread = first_run(&vars, &forge[..1], false);
    assert!(unread.contains(&format!("Whether owner/app's Actions settings allow nightworksio/herald@{commit} is unknown: their list of allowed actions could not be read")), "{unread}");
    let printed = first_run(&vars, &forge, true);
    assert!(!printed.contains("Actions settings"), "{printed}");
    let tokenless = untried(|trying| {
        let directory = tempfile::tempdir().unwrap();
        git(directory.path(), "git@github.com:owner/app.git");
        asked_where(
            directory.path(),
            &["--chat", "slack", "--action", commit.as_str(), "--yes"],
            "",
            (Some(key()), trying),
        )
        .1
    });
    assert!(tokenless.contains(&format!("Whether owner/app's Actions settings let a workflow run nightworksio/herald@{commit} and actions/checkout@")), "{tokenless}");
    assert!(
        tokenless.contains("is unknown: GITHUB_TOKEN is not set;"),
        "{tokenless}"
    );
}

#[test]
fn a_first_run_sends_github_token_to_an_enterprise_server_only_where_api_names_it() {
    let vars = BTreeMap::from([("GITHUB_TOKEN".to_owned(), "token".to_owned())]);
    let forge = [(
        "/v3/repos/owner/app/actions/permissions",
        200,
        r#"{"enabled":true,"allowed_actions":"all"}"#,
    )];
    let remote = "git@ghe.example:owner/app.git";
    let (derived, seen) = first_run_at((remote, &["--forge", "github"]), &vars, &forge);
    assert!(derived.contains("is unknown: GITHUB_TOKEN goes to https://ghe.example/api/v3 only where --api names it; give --api to read them.\n"), "{derived}");
    assert!(
        !seen.iter().any(|line| line.contains("ghe.example")),
        "{seen:?}"
    );
    let (named, seen) = first_run_at(
        (
            remote,
            &["--forge", "github", "--api", "https://ghe.example/api/v3"],
        ),
        &vars,
        &forge,
    );
    assert!(
        named.contains("owner/app's Actions settings allow nightworksio/herald@"),
        "{named}"
    );
    assert!(
        seen.iter().any(
            |line| line == "GET https://ghe.example/api/v3/repos/owner/app/actions/permissions"
        ),
        "{seen:?}"
    );
}

#[test]
fn doctor_reads_herald_s_own_actions_as_allowed_where_only_its_owner_s_are_and_no_source_api_on_another_host()
 {
    let own = doctored(
        (CONFIG, "git@github.com:nightworksio/herald.git"),
        &[(
            "/repos/nightworksio/herald/actions/permissions",
            200,
            r#"{"enabled":true,"allowed_actions":"local_only"}"#,
        )],
        |_| {},
    );
    assert!(
        own.out
            .contains("nightworksio/herald's Actions settings allow nightworksio/herald.\n"),
        "{}",
        own.out
    );
    let config = CONFIG.replace(
        "repository = \"cli/cli\"\n",
        "repository = \"cli/cli\"\napi = \"https://ghe.example/api/v3\"\n",
    );
    let other = doctored((&config, "git@other.example:cli/cli.git"), &[], |_| {});
    assert!(!other.out.contains("Actions settings"), "{}", other.out);
}

#[test]
fn doctor_judges_herald_at_the_ref_the_repository_s_workflows_pin_it_at() {
    let setup = setup(CONFIG);
    git(setup.directory.path(), "git@github.com:cli/cli.git");
    let workflows = setup.directory.path().join(".github/workflows");
    std::fs::create_dir_all(&workflows).unwrap();
    std::fs::write(
        workflows.join("herald.yml"),
        "on: release\njobs:\n  herald:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: nightworksio/herald@v0.1.0\n",
    )
    .unwrap();
    let world = answering(&[
        (
            PERMISSIONS,
            200,
            r#"{"enabled":true,"allowed_actions":"selected"}"#,
        ),
        (
            SELECTED,
            200,
            r#"{"patterns_allowed":["nightworksio/herald@v0.1.0"]}"#,
        ),
    ]);
    let run = herald(&setup, &world, &["doctor", "--online"]);
    assert!(
        run.out
            .contains("cli/cli's Actions settings allow nightworksio/herald@v0.1.0.\n"),
        "{}",
        run.out
    );
}
