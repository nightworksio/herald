use serde_json::json;

use super::hooked::*;
use super::world::*;
use crate::{DONE, STOPPED};

const DEPLOYMENTS: &str = r#"version = 1
[store]
kind = "git-branch"
key = { secret = "HERALD_STORE_KEY" }
[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }
[sources.cli]
kind = "github"
repository = "cli/cli"
signals = ["deployment"]
deployments = { environments = ["prod*"] }
webhook = { secret = "HERALD_WEBHOOK" }
[[routes]]
id = "public"
sources = ["cli"]
destination = "discord"
channel = "1566200000000000100"
template = "herald:deployment"
private = false
[[routes]]
id = "team"
sources = ["cli"]
destination = "discord"
channel = "1566200000000000200"
template = "herald:deployment"
private = true
"#;

const STATUS: &str = "deployment_status";

fn status(state: &str, environment: &str, visibility: &str) -> String {
    json!({
        "action": "created",
        "deployment": {
            "id": 42, "sha": "a1b2c3d", "ref": "v1.2.0", "task": "deploy",
            "environment": environment, "description": format!("{SECRET} rollout"),
            "creator": { "login": "octocat" }, "created_at": "2026-12-05T10:00:00Z",
        },
        "deployment_status": {
            "state": state, "description": format!("{SECRET} done"),
            "environment_url": "https://cli.example", "log_url": "https://github.com/cli/cli/actions/runs/7",
            "created_at": "2026-12-05T10:05:00Z", "updated_at": "2026-12-05T10:05:00Z",
        },
        "repository": {
            "id": 212_613_049, "name": "cli", "full_name": "cli/cli", "html_url": "https://github.com/cli/cli",
            "private": visibility != "public", "visibility": visibility,
        },
    })
    .to_string()
}

fn ran(config: &str, event: &str, payload: &str, world: &World) -> Run {
    let setup = setup_with(config, event);
    std::fs::write(setup.directory.path().join("event.json"), payload).unwrap();
    herald(&setup, world, &ANNOUNCE)
}

#[test]
fn a_deployment_by_webhook_reaches_the_routes_its_repository_s_visibility_allows() {
    for (visibility, answers, reached) in [
        ("private", &[(PRIVATE, 200, r#"{"id":"1"}"#)][..], (0, 1)),
        (
            "public",
            &[
                (PUBLIC, 200, r#"{"id":"1"}"#),
                (PRIVATE, 200, r#"{"id":"2"}"#),
            ][..],
            (1, 1),
        ),
    ] {
        let world = World::default();
        discord(&world, answers);
        let run = lambda(
            &world,
            DEPLOYMENTS,
            (STATUS, &status("success", "production", visibility)),
        );
        assert!(run.out.contains("team: announced (post)"), "{}", run.out);
        assert_eq!(
            (sent(&world, PUBLIC), sent(&world, PRIVATE)),
            reached,
            "{visibility}: {}",
            run.out
        );
        assert!(!run.err.contains(SECRET), "{}", run.err);
    }
}

#[test]
fn a_deployment_the_source_does_not_choose_is_announced_nowhere() {
    for payload in [
        status("success", "staging", "public"),
        status("in_progress", "production", "public"),
    ] {
        let world = World::default();
        let run = lambda(&world, DEPLOYMENTS, (STATUS, &payload));
        assert_eq!(
            sent(&world, PUBLIC) + sent(&world, PRIVATE),
            0,
            "{}",
            run.out
        );
    }
}

#[test]
fn a_ci_run_s_deployment_status_of_a_private_repository_reaches_only_a_private_route() {
    let world = World::default();
    discord(&world, &[(PRIVATE, 200, r#"{"id":"1"}"#)]);
    let run = ran(
        DEPLOYMENTS,
        STATUS,
        &status("failure", "production", "private"),
        &world,
    );
    assert_eq!(run.code, DONE, "{}{}", run.out, run.err);
    private_only(&world, &run);
}

#[test]
fn a_ci_run_s_deployment_the_source_does_not_take_or_choose_announces_nothing() {
    let released = DEPLOYMENTS
        .replace("signals = [\"deployment\"]", "signals = [\"release\"]")
        .replace("deployments = { environments = [\"prod*\"] }\n", "");
    let staged = status("success", "staging", "private");
    for (config, said) in [
        (
            released.as_str(),
            "The run's event is deployment_status, and the source announces no deployments of the repository; nothing to announce.\n",
        ),
        (
            DEPLOYMENTS,
            "The deployment, in the state it reached, is not one the source's deployments announce; nothing to announce.\n",
        ),
    ] {
        let run = ran(config, STATUS, &staged, &World::default());
        assert!(run.out.ends_with(said), "{}", run.out);
    }
    let garbled = ran(DEPLOYMENTS, "deployment", "{}", &World::default());
    assert_eq!(garbled.code, STOPPED);
    assert!(
        garbled
            .err
            .contains("GitHub's deployment event could not be read"),
        "{}",
        garbled.err
    );
}
