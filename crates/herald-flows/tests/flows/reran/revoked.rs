//! The operator's token revoked when the apply ends, wherever it arrived:
//! refused at sign-in, refused by a check, or used for a call (ADR-0068).

use herald_config::{Config, load};
use herald_core::SourceName;
use herald_flows::Done;
use serde_json::json;

use super::{Answers, CHOSEN, apply, done, refused, scripted, secrets};
use crate::boards::flaky_on;
use crate::harness::healthy;

pub(super) const DEVICE: &str = "https://gitlab.com/oauth/authorize_device";
pub(super) const SIGNED: &str = "https://gitlab.com/oauth/token";
pub(super) const USER: &str = "https://gitlab.com/api/v4/user";
pub(super) const INFO: &str = "https://gitlab.com/oauth/token/info";
pub(super) const REVOKE: &str = "https://gitlab.com/oauth/revoke";
const PROJECT: &str = "https://gitlab.com/api/v4/projects/g%2Fopen";

fn gitlab() -> Config {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }
[sources.lab]
kind = "gitlab"
repository = "g/open"
token = { secret = "HERALD_GITHUB_TOKEN" }
write = { token = { secret = "HERALD_RERUN" } }
sign_in = { client_id = "Iv23liClient" }
[views.kept]
sources = ["lab"]
mode = "kept"
reconcile = "1d"
[rules.flaky]
view = "kept"
flaky = { rerun = true }
every = "1h"
at = "00:00"
"#;
    load(
        "herald.toml",
        text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

/// The plan's answers: the failed pipeline 42 on `h1`, whose job `test`,
/// 420, failed.
fn planned() -> Answers {
    let pipelines = json!([{ "id": 42, "status": "failed", "web_url": "https://gitlab.com/g/open/-/pipelines/42" }]);
    let jobs = json!([{ "id": 420, "name": "test", "status": "failed" }]);
    vec![
        (
            "/pipelines?per_page=5&order_by=updated_at&sort=desc&status=failed&sha=h1",
            200,
            pipelines.to_string(),
        ),
        (
            "/pipelines/42/jobs?per_page=100&scope%5B%5D=failed&scope%5B%5D=canceled",
            200,
            jobs.to_string(),
        ),
    ]
}

/// The sign-in's answers up to the operator's token, then the operator it
/// names and the scopes GitLab says it holds.
fn signed_in(scopes: &[&str]) -> Answers {
    vec![
        (
            DEVICE,
            200,
            json!({ "device_code": "device-value", "user_code": "WDJB-MJHT",
                "verification_uri": "https://gitlab.com/oauth/device", "expires_in": 900 })
            .to_string(),
        ),
        (
            SIGNED,
            200,
            json!({ "access_token": "operator-value" }).to_string(),
        ),
        (
            USER,
            200,
            json!({ "id": 42, "username": "maintainer" }).to_string(),
        ),
        (INFO, 200, json!({ "scope": scopes }).to_string()),
    ]
}

fn revoked() -> Answers {
    vec![(REVOKE, 200, "{}".to_owned())]
}

#[test]
fn an_operator_s_token_is_revoked_whether_it_was_refused_at_sign_in_or_by_a_check() {
    let config = gitlab();
    let unwritten = json!({ "permissions": { "project_access": { "access_level": 20 } } });
    let cases = [
        (
            [planned(), signed_in(&["api"]), revoked()].concat(),
            "can do more than read",
        ),
        (
            [
                planned(),
                signed_in(&["read_api"]),
                vec![(PROJECT, 200, unwritten.to_string())],
                revoked(),
            ]
            .concat(),
            "holds triage",
        ),
    ];
    for (answers, said) in cases {
        let store = healthy();
        flaky_on(&store, ("lab", "gitlab.com", "g/open"), "Change");
        let script = scripted(&[answers]);
        let applied = apply((&config, &store, &secrets()), &script, (CHOSEN, None));
        assert!(
            refused(&applied).contains(said),
            "{said}: {:?}",
            applied.applied
        );
        let seen = script.seen();
        assert_eq!(
            seen.last().map(String::as_str),
            Some("POST https://gitlab.com/oauth/revoke"),
            "{said}"
        );
        assert_eq!(
            script.bodies().last().cloned().map(String::from_utf8),
            Some(Ok("token=operator-value&client_id=Iv23liClient".to_owned())),
            "{said}"
        );
        assert!(
            applied.unrevoked.is_empty(),
            "{said}: {:?}",
            applied.unrevoked
        );
    }
    let store = healthy();
    flaky_on(&store, ("lab", "gitlab.com", "g/open"), "Change");
    let declined = scripted(&[
        planned(),
        vec![
            signed_in(&[])[0].clone(),
            (SIGNED, 200, json!({ "error": "access_denied" }).to_string()),
        ],
    ]);
    let applied = apply((&config, &store, &secrets()), &declined, (CHOSEN, None));
    assert!(matches!(done(&applied).as_slice(), [Done::Refused(_)]));
    assert!(
        declined
            .seen()
            .iter()
            .all(|line| !line.ends_with("/revoke"))
    );
}

#[test]
fn a_token_the_forge_does_not_revoke_is_said_without_the_token() {
    let config = gitlab();
    let store = healthy();
    flaky_on(&store, ("lab", "gitlab.com", "g/open"), "Change");
    let script = scripted(&[
        planned(),
        signed_in(&["api"]),
        vec![(REVOKE, 503, "operator-value".to_owned())],
    ]);
    let applied = apply((&config, &store, &secrets()), &script, (CHOSEN, None));
    assert!(refused(&applied).contains("can do more than read"));
    let [(source, why)] = applied.unrevoked.as_slice() else {
        panic!("{:?}", applied.unrevoked);
    };
    assert_eq!(source, &SourceName::new("lab"));
    assert!(why.contains("503"), "{why}");
    assert!(!why.contains("operator-value"), "{why}");
}
