use herald_crypto::RingSigner;
use herald_ports::{Algorithm, Secret, Signer as _};
use serde_json::json;

use super::world::*;
use crate::{DONE, STOPPED};

const PUBLIC: &str = "/channels/1566200000000000100/messages";
const PRIVATE: &str = "/channels/1566200000000000200/messages";
const SECRET: &str = "Phoenix";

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

fn sent(world: &World, channel: &str) -> usize {
    let seen = world.state.lock().unwrap().seen.clone();
    seen.iter().filter(|line| line.ends_with(channel)).count()
}

fn private_only(world: &World, run: &Run) {
    assert_eq!(sent(world, PRIVATE), 1, "{}{}", run.out, run.err);
    assert_eq!(sent(world, PUBLIC), 0, "{}", run.out);
    assert!(!run.out.contains(SECRET), "{}", run.out);
    assert!(!run.err.contains(SECRET), "{}", run.err);
}

fn lambda(world: &World, payload: &str) -> Run {
    let mut setup = setup(DEPLOYMENTS);
    for (name, value) in [
        ("AWS_LAMBDA_RUNTIME_API", "127.0.0.1:9001"),
        ("HERALD_WEBHOOK", "hook-secret"),
    ] {
        setup.vars.insert(name.to_owned(), value.to_owned());
    }
    let signature = on_tokio(RingSigner::default().sign(
        Algorithm::HmacSha256,
        &Secret::new("HERALD_WEBHOOK", "hook-secret"),
        payload.as_bytes(),
    ))
    .unwrap();
    world.state.lock().unwrap().invocations.push_back(json!({
        "version": "2.0",
        "requestContext": { "http": { "method": "POST" } },
        "rawPath": "/hooks/cli",
        "rawQueryString": "",
        "headers": {
            "x-hub-signature-256": format!("sha256={}", herald_core::hex(&signature)),
            "x-github-event": "deployment_status",
            "x-github-delivery": "d-1",
        },
        "body": payload,
        "isBase64Encoded": false,
    }));
    herald(&setup, world, &["lambda"])
}

#[test]
fn a_private_repository_s_deployment_by_webhook_reaches_only_a_private_route() {
    let world = World::default();
    discord(&world, &[(PRIVATE, 200, r#"{"id":"1"}"#)]);
    let run = lambda(&world, &status("success", "production", "private"));
    assert!(run.out.contains("team: announced (post)"), "{}", run.out);
    private_only(&world, &run);
}

#[test]
fn a_public_repository_s_deployment_by_webhook_reaches_every_route() {
    let world = World::default();
    discord(
        &world,
        &[
            (PUBLIC, 200, r#"{"id":"1"}"#),
            (PRIVATE, 200, r#"{"id":"2"}"#),
        ],
    );
    let run = lambda(&world, &status("success", "production", "public"));
    assert!(run.out.contains("public: announced (post)"), "{}", run.out);
    assert_eq!(sent(&world, PUBLIC), 1, "{}", run.out);
    assert_eq!(sent(&world, PRIVATE), 1, "{}", run.out);
}

#[test]
fn a_deployment_the_source_does_not_choose_is_announced_nowhere() {
    for payload in [
        status("success", "staging", "public"),
        status("in_progress", "production", "public"),
    ] {
        let world = World::default();
        let run = lambda(&world, &payload);
        assert_eq!(
            sent(&world, PUBLIC) + sent(&world, PRIVATE),
            0,
            "{}",
            run.out
        );
    }
}

#[test]
fn a_ci_run_s_deployment_status_event_of_a_private_repository_reaches_only_a_private_route() {
    let setup = setup_with(DEPLOYMENTS, "deployment_status");
    std::fs::write(
        setup.directory.path().join("event.json"),
        status("failure", "production", "private"),
    )
    .unwrap();
    let world = World::default();
    discord(&world, &[(PRIVATE, 200, r#"{"id":"1"}"#)]);
    let run = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(run.code, DONE, "{}{}", run.out, run.err);
    private_only(&world, &run);
}

#[test]
fn a_ci_run_s_deployment_event_the_source_does_not_take_announces_nothing() {
    let released = DEPLOYMENTS
        .replace("signals = [\"deployment\"]", "signals = [\"release\"]")
        .replace("deployments = { environments = [\"prod*\"] }\n", "");
    let unsignalled = setup_with(&released, "deployment_status");
    let run = herald(&unsignalled, &World::default(), &ANNOUNCE);
    assert!(
        run.out.ends_with(
            "The run's event is deployment_status, and the source announces no deployments of the repository; nothing to announce.\n"
        ),
        "{}",
        run.out
    );
    let staged = setup_with(DEPLOYMENTS, "deployment_status");
    std::fs::write(
        staged.directory.path().join("event.json"),
        status("success", "staging", "private"),
    )
    .unwrap();
    let run = herald(&staged, &World::default(), &ANNOUNCE);
    assert!(
        run.out.ends_with(
            "The deployment, in the state it reached, is not one the source's deployments announce; nothing to announce.\n"
        ),
        "{}",
        run.out
    );
}

#[test]
fn a_ci_run_s_garbled_deployment_event_stops_the_announcement() {
    let garbled = setup_with(DEPLOYMENTS, "deployment");
    std::fs::write(garbled.directory.path().join("event.json"), "{}").unwrap();
    let run = herald(&garbled, &World::default(), &ANNOUNCE);
    assert_eq!(run.code, STOPPED);
    assert!(
        run.err
            .contains("GitHub's deployment event could not be read"),
        "{}",
        run.err
    );
}

fn setup_with(config: &str, event: &str) -> Setup {
    let mut setup = setup(config);
    setup
        .vars
        .insert("GITHUB_EVENT_NAME".to_owned(), event.to_owned());
    setup
}
