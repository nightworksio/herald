use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use clap::Parser as _;
use herald_crypto::keygen::{Bits, rsa_key};
use herald_ports::{Base, Outbound};
use lunarlight_crypto::{BOX_KEY_LENGTH, BoxPrivateKey};
use lunarlight_crypto::{decode_base64, encode_base64};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::{Headers, Http, HttpError, Request, Response};
use serde_json::{Value, json};

use super::*;
use crate::cli::{Cli, Command};
use crate::{Connection, Connector};

/// A forge answering each request by its method and URL, keeping each; a
/// request it holds no answer for reaches nothing.
#[derive(Clone, Default)]
pub(super) struct Fake(Arc<Mutex<Faked>>);

#[derive(Default)]
struct Faked {
    answers: BTreeMap<String, (u16, String)>,
    headers: BTreeMap<String, (&'static str, String)>,
    seen: Vec<Request>,
}

impl Fake {
    /// A forge answering each of `answers`, a method and URL each.
    pub(super) fn answering(answers: &[(&str, u16, Value)]) -> Self {
        let fake = Self::default();
        for (asked, status, body) in answers {
            fake.answer(asked, *status, body);
        }
        fake
    }

    /// `asked` answered with `status` and `body` from now on.
    pub(super) fn answer(&self, asked: &str, status: u16, body: &Value) {
        let text = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        self.0
            .lock()
            .unwrap()
            .answers
            .insert(asked.to_owned(), (status, text));
    }

    /// What answers `asked` carries the header `name`, holding `value`.
    pub(super) fn sending(&self, asked: &str, name: &'static str, value: &str) {
        self.0
            .lock()
            .unwrap()
            .headers
            .insert(asked.to_owned(), (name, value.to_owned()));
    }

    /// Each request, as its method and URL, in order.
    pub(super) fn seen(&self) -> Vec<String> {
        self.requests()
            .iter()
            .map(|request| {
                format!(
                    "{} {}",
                    request.method.as_str(),
                    request.url.expose().as_str()
                )
            })
            .collect()
    }

    /// Each request, in order.
    pub(super) fn requests(&self) -> Vec<Request> {
        self.0.lock().unwrap().seen.clone()
    }
}

impl Http for Fake {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let mut faked = self.0.lock().unwrap();
        let asked = format!(
            "{} {}",
            request.method.as_str(),
            request.url.expose().as_str()
        );
        faked.seen.push(request);
        let headers = Headers::received(
            faked
                .headers
                .get(&asked)
                .map(|(name, value)| (*name, value.as_str())),
        );
        faked
            .answers
            .get(&asked)
            .map(|(status, body)| Response::new(*status, headers, body.clone().into_bytes()))
            .ok_or(herald_testing::late())
    }
}

/// `run` given connections to `fake`; a base naming `unreachable` is
/// reached by none.
pub(super) fn reached<T>(fake: &Fake, run: impl FnOnce(Connect<'_>) -> T) -> T {
    let making = |base: Base<'_>, _: &Outbound| {
        if base.to_string().contains("unreachable") {
            Err(format!("{base} cannot be reached"))
        } else {
            Ok(Connection::new(fake.clone()))
        }
    };
    let connector = Connector::new(&making, &crate::waiting);
    run(&connector)
}

/// `future` run to its end on a runtime like the binary's own.
pub(super) fn ended<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// A GitHub App's private key, made once.
pub(super) fn app_key() -> &'static str {
    static KEY: OnceLock<String> = OnceLock::new();
    KEY.get_or_init(|| rsa_key(Bits::Rsa2048).unwrap().private.as_str().to_owned())
}

/// The repository's sealing key pair, as the tests' forge holds it.
pub(super) fn repository_key() -> BoxPrivateKey {
    BoxPrivateKey::new(&Secret::new(vec![9_u8; BOX_KEY_LENGTH])).unwrap()
}

/// The repository's public sealing key in base64, as GitHub answers it.
pub(super) fn repository_public() -> String {
    encode_base64(
        RustCrypto::new(())
            .box_public_half(&repository_key())
            .as_bytes(),
    )
}

/// What `sealed` holds, opened under the repository's key.
pub(super) fn unsealed(sealed: &[u8]) -> Vec<u8> {
    RustCrypto::new(())
        .opened_box(&repository_key(), sealed)
        .unwrap()
        .expose()
        .clone()
}

/// What a hook's URL is in the tests.
pub(super) const CANARY: &str = "https://discord.com/api/webhooks/1/canary";

/// What one import did.
struct Ran {
    result: Result<u8, String>,
    out: String,
}

/// `herald import` with `args` into the config at `config` in `directory`,
/// in the environment `vars`, the operator answering `answers`.
fn import(
    (directory, config): (&Path, &str),
    fake: &Fake,
    (args, vars): (&[&str], &[(&str, &str)]),
    answers: &str,
) -> Ran {
    let path = directory.join(config).display().to_string();
    let mut all = vec!["herald", "import"];
    all.extend(args);
    let Command::Import(asked) = Cli::try_parse_from(all).unwrap().command else {
        panic!("not an import");
    };
    let vars = vars
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect::<BTreeMap<_, _>>();
    let mut answers = answers.as_bytes();
    let mut out = Vec::new();
    let result = reached(fake, |connect| {
        ended(importing(
            &path,
            &asked,
            (&vars, connect),
            &mut answers,
            &mut out,
        ))
    })
    .map_err(|why| why.to_string());
    Ran {
        result,
        out: String::from_utf8(out).unwrap(),
    }
}

const GITHUB: &str = "https://api.github.com";

const STORE: [&str; 11] = [
    "webhooks",
    "--forge",
    "github",
    "--repo",
    "o/r",
    "--token-secret",
    "READ",
    "--store-secrets",
    "--app-secret",
    "APP_ID",
    "APP_KEY",
];

fn app_vars() -> Vec<(&'static str, &'static str)> {
    vec![
        ("READ", "read-value"),
        ("APP_ID", "12"),
        ("APP_KEY", app_key()),
    ]
}

/// A GitHub repository holding one Discord hook, its App installed with
/// what the import asks.
fn github_forge() -> Fake {
    let public = repository_public();
    let hook = format!("{CANARY}/github");
    Fake::answering(&[
        (
            &format!("GET {GITHUB}/repos/o/r/hooks?per_page=50&page=1"),
            200,
            json!([{"id": 1, "active": true, "events": ["release", "push", "issue_comment", "ping"], "config": {"url": hook}}]),
        ),
        (
            &format!("GET {GITHUB}/repos/o/r/installation"),
            200,
            json!({"id": 9, "app_id": 12}),
        ),
        (
            &format!("POST {GITHUB}/app/installations/9/access_tokens"),
            201,
            json!({"token": "minted-value", "expires_at": "2100-01-01T00:00:00Z", "permissions": {"secrets": "write", "repository_hooks": "read", "metadata": "read"}, "repositories": [{"id": 1, "name": "r", "full_name": "o/r"}]}),
        ),
        (
            &format!("GET {GITHUB}/repos/o/r/actions/secrets/public-key"),
            200,
            json!({"key_id": "k1", "key": public}),
        ),
        (
            &format!("GET {GITHUB}/repos/o/r/hooks/1/config"),
            200,
            json!({"url": hook, "content_type": "json"}),
        ),
        (
            &format!("GET {GITHUB}/repos/o/r/actions/secrets/HERALD_DISCORD_WEBHOOK"),
            404,
            json!({}),
        ),
        (
            &format!("PUT {GITHUB}/repos/o/r/actions/secrets/HERALD_DISCORD_WEBHOOK"),
            201,
            Value::Null,
        ),
        (
            &format!("DELETE {GITHUB}/installation/token"),
            204,
            Value::Null,
        ),
    ])
}

#[test]
fn a_github_hook_is_written_and_its_url_sealed_into_an_actions_secret_with_a_narrowed_token_revoked_last()
 {
    let directory = tempfile::tempdir().unwrap();
    let fake = github_forge();
    let mut args = STORE.to_vec();
    args.push("--yes");
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (&args, &app_vars()),
        "",
    );
    assert_eq!(ran.result, Ok(DONE), "{}", ran.out);
    let seen = fake.seen();
    assert_eq!(
        seen,
        [
            format!("GET {GITHUB}/repos/o/r/hooks?per_page=50&page=1"),
            format!("GET {GITHUB}/repos/o/r/installation"),
            format!("POST {GITHUB}/app/installations/9/access_tokens"),
            format!("GET {GITHUB}/repos/o/r/actions/secrets/public-key"),
            format!("GET {GITHUB}/repos/o/r/hooks/1/config"),
            format!("GET {GITHUB}/repos/o/r/actions/secrets/HERALD_DISCORD_WEBHOOK"),
            format!("PUT {GITHUB}/repos/o/r/actions/secrets/HERALD_DISCORD_WEBHOOK"),
            format!("DELETE {GITHUB}/installation/token"),
        ]
    );
    let requests = fake.requests();
    let minted: Value = serde_json::from_slice(&requests[2].body).unwrap();
    assert_eq!(
        minted,
        json!({"repositories": ["r"], "permissions": {"secrets": "write", "repository_hooks": "read", "metadata": "read"}})
    );
    let put: Value = serde_json::from_slice(&requests[6].body).unwrap();
    assert_eq!(put["key_id"], "k1");
    let sealed = decode_base64(put["encrypted_value"].as_str().unwrap()).unwrap();
    assert_eq!(unsealed(&sealed), CANARY.as_bytes());
    for request in &requests {
        assert!(!request.url.expose().contains("canary"));
        assert!(!String::from_utf8_lossy(&request.body).contains("canary"));
    }
    let written = std::fs::read_to_string(directory.path().join("herald.toml")).unwrap();
    assert!(!written.contains("canary"));
    assert!(written.contains("HERALD_DISCORD_WEBHOOK"), "{written}");
    assert!(!ran.out.contains("canary"));
    for line in [
        "hook 1 of o/r: release: mapped",
        "hook 1 of o/r: push: mapped partly: a tag is announced; a branch's push or creation has no equivalent",
        "hook 1 of o/r: issue_comment: no equivalent: herald announces no comments",
        "hook 1 of o/r: ping: not read",
        "stored HERALD_DISCORD_WEBHOOK as an Actions secret of o/r",
        "Your old setup still posts; switch it off after `herald doctor --online --post` passes, or each event posts twice.",
    ] {
        assert!(ran.out.contains(line), "{line}\n{}", ran.out);
    }
    assert!(!ran.out.contains("Set the secret HERALD_DISCORD_WEBHOOK"));
}

#[test]
fn a_print_names_each_secret_it_would_store_and_mints_writes_and_stores_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let fake = github_forge();
    let mut args = STORE.to_vec();
    args.push("--dry-run");
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (&args, &app_vars()),
        "",
    );
    assert_eq!(ran.result, Ok(DONE));
    assert_eq!(fake.seen().len(), 1);
    assert!(!directory.path().join("herald.toml").exists());
    assert!(ran.out.contains("version = 1"));
    assert!(
        ran.out
            .contains("would store HERALD_DISCORD_WEBHOOK as an Actions secret of o/r"),
        "{}",
        ran.out
    );
}

#[test]
fn an_import_declined_or_mapping_nothing_writes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let fake = github_forge();
    let args = &STORE[..7];
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (args, &app_vars()),
        "n\n",
    );
    assert_eq!(ran.result, Ok(STOPPED));
    assert!(ran.out.ends_with("Nothing was written.\n"), "{}", ran.out);
    assert!(!directory.path().join("herald.toml").exists());
    fake.answer(
        &format!("GET {GITHUB}/repos/o/r/hooks?per_page=50&page=1"),
        200,
        &json!([{"id": 2, "active": true, "events": ["fork"], "config": {"url": CANARY}}]),
    );
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (args, &app_vars()),
        "",
    );
    assert_eq!(ran.result, Ok(STOPPED));
    assert_eq!(
        ran.out,
        "hook 2 of o/r: fork: no equivalent: herald announces no forks\nNothing maps to what herald announces; nothing was written.\n"
    );
}

#[test]
fn an_import_into_a_config_that_does_not_load_or_cannot_be_read_writes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let fake = github_forge();
    let args = [&STORE[..7], &["--yes"]].concat();
    std::fs::write(
        directory.path().join("herald.toml"),
        "version = 1\nunknown = true\n",
    )
    .unwrap();
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (&args, &app_vars()),
        "",
    );
    let why = ran.result.unwrap_err();
    assert!(why.ends_with("\nNothing was written."), "{why}");
    assert_eq!(
        std::fs::read_to_string(directory.path().join("herald.toml")).unwrap(),
        "version = 1\nunknown = true\n"
    );
    std::fs::create_dir(directory.path().join("dir.toml")).unwrap();
    let ran = import(
        (directory.path(), "dir.toml"),
        &fake,
        (&args, &app_vars()),
        "",
    );
    assert!(
        ran.result
            .unwrap_err()
            .contains("dir.toml could not be read"),
        "{}",
        ran.out
    );
}

#[test]
fn an_import_into_an_existing_config_adds_to_it_once_confirmed() {
    let directory = tempfile::tempdir().unwrap();
    let fake = github_forge();
    let args = &STORE[..7];
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (args, &app_vars()),
        "y\n",
    );
    assert_eq!(ran.result, Ok(DONE), "{}", ran.out);
    let first = std::fs::read_to_string(directory.path().join("herald.toml")).unwrap();
    assert!(first.starts_with("#:schema "), "{first}");
    assert!(ran.out.contains(
        "Set the secret HERALD_DISCORD_WEBHOOK to the URL shown on hook 1 of o/r's page in the forge's settings, or the one your old setup reads."
    ));
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (args, &app_vars()),
        "y\n",
    );
    assert_eq!(ran.result, Ok(DONE), "{}", ran.out);
    let second = std::fs::read_to_string(directory.path().join("herald.toml")).unwrap();
    assert!(second.contains("[destinations.discord]\n"), "{second}");
    assert!(second.contains("[destinations.discord-2]\n"), "{second}");
    assert!(second.len() > first.len());
    assert!(second.contains("HERALD_DISCORD_2_WEBHOOK"), "{second}");
    std::fs::write(directory.path().join("herald.toml"), "destinations = 1\n").unwrap();
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (args, &app_vars()),
        "y\n",
    );
    assert_eq!(
        ran.result,
        Err("destinations is not written as a table; edit it by hand".to_owned())
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("herald.toml")).unwrap(),
        "destinations = 1\n"
    );
}

#[test]
fn each_flag_that_does_not_fit_is_refused_before_anything_is_read() {
    let base = ["webhooks", "--token-secret", "READ"];
    for (args, why) in [
        (
            vec!["--forge", "gitlab", "--org", "o"],
            "--org names a GitHub or Forgejo organization; give --group on GitLab",
        ),
        (
            vec!["--forge", "github", "--group", "g"],
            "--group names a GitLab group; give --org on GitHub or Forgejo",
        ),
        (
            vec!["--forge", "github", "--repo", "o/r/x"],
            "o/r/x is no path the forge takes; give it as owner/name",
        ),
        (
            vec!["--forge", "github", "--org", "o/x"],
            "o/x is no path the forge takes; give it as an organization's name",
        ),
        (
            vec!["--forge", "gitlab", "--group", "g/../x"],
            "g/../x is no path the forge takes; give it as a group's full path, such as group/subgroup",
        ),
        (
            vec!["--forge", "github", "--repo", "o/r", "--replace"],
            "--app-secret, --write-token-secret and --replace hold for --store-secrets; give it, or leave them out",
        ),
        (
            vec![
                "--forge",
                "github",
                "--repo",
                "o/r",
                "--app-secret",
                "ID",
                "KEY",
            ],
            "--app-secret, --write-token-secret and --replace hold for --store-secrets; give it, or leave them out",
        ),
        (
            vec![
                "--forge",
                "gitlab",
                "--repo",
                "g/p",
                "--write-token-secret",
                "WRITE",
            ],
            "--app-secret, --write-token-secret and --replace hold for --store-secrets; give it, or leave them out",
        ),
        (
            vec!["--forge", "forgejo", "--org", "o", "--store-secrets"],
            "--store-secrets writes into one repository's secrets; give --repo",
        ),
        (
            vec![
                "--forge",
                "github",
                "--repo",
                "o/r",
                "--store-secrets",
                "--write-token-secret",
                "W",
            ],
            "--store-secrets on GitHub writes with a GitHub App",
        ),
        (
            vec![
                "--forge",
                "gitlab",
                "--repo",
                "g/p",
                "--store-secrets",
                "--app-secret",
                "APP_ID",
                "APP_KEY",
            ],
            "--store-secrets on GitLab or Forgejo writes with --write-token-secret, and no --app-secret; it must be a token holding the api scope alone",
        ),
        (
            vec![
                "--forge",
                "forgejo",
                "--repo",
                "o/r",
                "--store-secrets",
                "--write-token-secret",
                "UNSET",
            ],
            "--write-token-secret names a variable the environment does not set",
        ),
    ] {
        let refused = refused_unread(&[&base[..], &args].concat());
        assert!(refused.starts_with(why), "{refused}");
    }
}

/// What an import with `args` is refused with, no request made.
fn refused_unread(args: &[&str]) -> String {
    let directory = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (args, &app_vars()),
        "",
    );
    assert_eq!(fake.seen(), Vec::<String>::new());
    ran.result.unwrap_err()
}

#[test]
fn a_read_token_the_environment_does_not_set_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let ran = import(
        (directory.path(), "herald.toml"),
        &Fake::default(),
        (
            &[
                "webhooks",
                "--token-secret",
                "READ",
                "--forge",
                "forgejo",
                "--repo",
                "o/r",
            ],
            &[],
        ),
        "",
    );
    assert_eq!(
        ran.result,
        Err("--token-secret names a variable the environment does not set".to_owned())
    );
}

/// A GitLab project holding a Discord hook and Slack integration, its
/// write token as the import asks.
fn gitlab_forge() -> Fake {
    let gitlab = "https://gitlab.com/api/v4";
    Fake::answering(&[
        (
            &format!("GET {gitlab}/projects/g%2Fp/hooks?per_page=50&page=1"),
            200,
            json!([{"id": 3, "url": CANARY, "releases_events": true, "push_events": true}]),
        ),
        (
            &format!("GET {gitlab}/projects/g%2Fp/integrations?per_page=50&page=1"),
            200,
            json!([{"id": 4, "slug": "slack", "active": true, "merge_requests_events": true}, {"id": 5, "slug": "jira", "active": true}]),
        ),
        (
            &format!("GET {gitlab}/personal_access_tokens/self"),
            200,
            json!({"name": "herald", "active": true, "scopes": ["api"], "user_id": 7}),
        ),
        (
            &format!("GET {gitlab}/projects/g%2Fp/members/all/7"),
            200,
            json!({"access_level": 40}),
        ),
        (
            &format!("GET {gitlab}/projects/g%2Fp/variables/HERALD_DISCORD_WEBHOOK"),
            404,
            json!({}),
        ),
        (
            &format!("POST {gitlab}/projects/g%2Fp/variables"),
            201,
            json!({"key": "HERALD_DISCORD_WEBHOOK", "value": CANARY}),
        ),
    ])
}

#[test]
fn a_gitlab_hook_is_stored_as_a_masked_variable_and_an_integration_is_named_to_set_by_hand() {
    let directory = tempfile::tempdir().unwrap();
    let fake = gitlab_forge();
    let args = [
        "webhooks",
        "--forge",
        "gitlab",
        "--repo",
        "g/p",
        "--token-secret",
        "READ",
        "--store-secrets",
        "--write-token-secret",
        "WRITE",
        "--yes",
    ];
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (&args, &[("READ", "read-value"), ("WRITE", "write-value")]),
        "",
    );
    assert_eq!(ran.result, Ok(DONE), "{}", ran.out);
    let requests = fake.requests();
    let printing = [&args[..10], &["--print"]].concat();
    let printed = import(
        (directory.path(), "printed.toml"),
        &fake,
        (
            &printing,
            &[("READ", "read-value"), ("WRITE", "write-value")],
        ),
        "",
    );
    assert!(
        printed
            .out
            .contains("would store HERALD_DISCORD_WEBHOOK as a masked CI/CD variable of g/p"),
        "{}",
        printed.out
    );
    let posted: Value = serde_json::from_slice(&requests.last().unwrap().body).unwrap();
    assert_eq!(
        posted,
        json!({"key": "HERALD_DISCORD_WEBHOOK", "value": CANARY, "masked": true, "raw": true, "protected": false})
    );
    assert!(!ran.out.contains("canary"));
    for line in [
        "integration slack of g/p: merge requests: mapped",
        "integration jira of g/p: jira: no equivalent: it posts to no chat herald posts to",
        "stored HERALD_DISCORD_WEBHOOK as a masked CI/CD variable of g/p",
        "HERALD_SLACK_WEBHOOK is not stored: GitLab's documentation does not say an integration's settings are read back with its webhook; set it to the URL shown on integration slack of g/p's page in the forge's settings",
    ] {
        assert!(ran.out.contains(line), "{line}\n{}", ran.out);
    }
}

#[test]
fn subscriptions_pasted_from_slack_or_teams_are_written_for_the_channel_asked() {
    let directory = tempfile::tempdir().unwrap();
    let fake = Fake::default();
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (&["github-chat", "--from", "slack"], &[]),
        "/github subscribe o/r releases\n\nC0123456789\ny\n",
    );
    assert_eq!(ran.result, Ok(DONE), "{}", ran.out);
    assert!(ran.out.starts_with("Paste the /github subscribe commands"));
    let written = std::fs::read_to_string(directory.path().join("herald.toml")).unwrap();
    assert!(written.contains("C0123456789"), "{written}");
    assert!(ran.out.contains("Set the secret HERALD_SLACK_TOKEN to the bot's credential, as herald's setup page for its chat says."), "{}", ran.out);
    let ran = import(
        (directory.path(), "teams.toml"),
        &fake,
        (
            &[
                "github-chat",
                "--from",
                "teams",
                "--channel",
                "19:a@thread.tacv2",
            ],
            &[],
        ),
        "/github subscribe o/r issues\n\n00000000-0000-0000-0000-000000000001\ncontoso.onmicrosoft.com\ny\n",
    );
    assert_eq!(ran.result, Ok(DONE), "{}", ran.out);
    let written = std::fs::read_to_string(directory.path().join("teams.toml")).unwrap();
    assert!(
        written.contains(
            "app_id = \"00000000-0000-0000-0000-000000000001\"\ntenant = \"contoso.onmicrosoft.com\"\n"
        ),
        "{written}"
    );
    let ran = import(
        (directory.path(), "none.toml"),
        &fake,
        (&["github-chat", "--from", "slack", "--yes"], &[]),
        "/github subscribe o/r releases\n\n",
    );
    assert_eq!(
        ran.result,
        Err("The channel's id, such as C0123456789 has no default; give --channel".to_owned())
    );
    let ran = import(
        (directory.path(), "none.toml"),
        &fake,
        (
            &["github-chat", "--from", "slack", "--channel", " ", "--yes"],
            &[],
        ),
        "/github subscribe o/r releases\n\n",
    );
    assert_eq!(ran.result, Err("--channel: answer it".to_owned()));
}

#[test]
fn the_repository_asked_defaults_to_the_origin_of_the_repository_holding_the_workflows() {
    let directory = tempfile::tempdir().unwrap();
    let git = directory.path().join(".git");
    std::fs::create_dir(&git).unwrap();
    std::fs::write(
        git.join("config"),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    )
    .unwrap();
    let flows = directory.path().join("flows");
    std::fs::create_dir(&flows).unwrap();
    std::fs::write(
        flows.join("release.yml"),
        "on: release\njobs:\n  a:\n    steps:\n      - uses: sarisia/actions-status-discord@v1\n        with:\n          webhook: ${{ secrets.DISCORD }}\n",
    )
    .unwrap();
    let dir = flows.display().to_string();
    let ran = import(
        (directory.path(), "herald.toml"),
        &Fake::default(),
        (&["workflows", "--dir", &dir, "--yes"], &[]),
        "",
    );
    assert_eq!(ran.result, Ok(DONE), "{}", ran.out);
    let written = std::fs::read_to_string(directory.path().join("herald.toml")).unwrap();
    assert!(written.contains("repository = \"o/r\""), "{written}");
}

#[test]
fn workflow_files_are_read_from_the_directory_for_the_repository_asked() {
    let directory = tempfile::tempdir().unwrap();
    let flows = directory.path().join("flows");
    std::fs::create_dir(&flows).unwrap();
    std::fs::write(
        flows.join("release.yml"),
        "on:\n  release:\n    types: [published]\njobs:\n  a:\n    steps:\n      - uses: sarisia/actions-status-discord@v1\n        with:\n          webhook: ${{ secrets.DISCORD }}\n",
    )
    .unwrap();
    std::fs::write(flows.join("notes.txt"), "not a workflow").unwrap();
    std::fs::write(flows.join("other.yaml"), "on: [fork]\n").unwrap();
    let most = usize::try_from(workflows::MOST_BYTES).unwrap();
    std::fs::write(flows.join("large.yml"), vec![0xff; most + 1]).unwrap();
    std::fs::write(flows.join("binary.yml"), vec![0xff; most]).unwrap();
    std::fs::write(
        flows.join("edge.yml"),
        format!("on: release\n#{}", "x".repeat(most - 13)),
    )
    .unwrap();
    let fake = Fake::default();
    let dir = flows.display().to_string();
    let ran = import(
        (directory.path(), "herald.toml"),
        &fake,
        (&["workflows", "--dir", &dir, "--repo", "o/r", "--yes"], &[]),
        "",
    );
    assert_eq!(ran.result, Ok(DONE), "{}", ran.out);
    for line in [
        "large.yml: the file, which is larger than 1048576 bytes: not read",
        "binary.yml: the file, which is not UTF-8: not read",
    ] {
        assert!(ran.out.contains(line), "{}", ran.out);
    }
    assert!(!ran.out.contains("edge.yml: the file"), "{}", ran.out);
    assert!(ran.out.contains("other.yaml: on fork: "), "{}", ran.out);
    let written = std::fs::read_to_string(directory.path().join("herald.toml")).unwrap();
    assert!(written.contains("repository = \"o/r\""), "{written}");
    for (name, why) in [
        ("dir", "Is a directory"),
        ("dead", "No such file or directory"),
    ] {
        let odd = directory.path().join(name);
        std::fs::create_dir(&odd).unwrap();
        let file = odd.join(format!("{name}.yml"));
        if name == "dir" {
            std::fs::create_dir(&file).unwrap();
        } else {
            std::os::unix::fs::symlink(odd.join("missing"), &file).unwrap();
        }
        let dir = odd.display().to_string();
        let ran = import(
            (directory.path(), "odd.toml"),
            &fake,
            (&["workflows", "--dir", &dir, "--repo", "o/r", "--yes"], &[]),
            "",
        );
        let refused = ran.result.unwrap_err();
        assert!(
            refused.starts_with(&format!("{} could not be read: ", file.display()))
                && refused.contains(why),
            "{refused}"
        );
    }
    let ran = import(
        (directory.path(), "other.toml"),
        &fake,
        (
            &[
                "workflows",
                "--forge",
                "forgejo",
                "--dir",
                &dir,
                "--repo",
                "o/r/x",
                "--yes",
            ],
            &[],
        ),
        "",
    );
    assert_eq!(
        ran.result,
        Err("--repo: give the repository as owner/name".to_owned())
    );
    let missing = directory.path().join("missing").display().to_string();
    let ran = import(
        (directory.path(), "other.toml"),
        &fake,
        (&["workflows", "--dir", &missing, "--yes"], &[]),
        "",
    );
    assert!(
        ran.result
            .unwrap_err()
            .starts_with(&format!("{missing} could not be read: "))
    );
}

#[test]
fn a_first_letter_is_capitalised_and_nothing_stays_nothing() {
    assert_eq!(capitalised("your setup"), "Your setup");
    assert_eq!(capitalised(""), "");
    assert_eq!(workflows::file_name(Path::new("/")), "");
}

#[test]
fn a_secret_is_stored_where_it_is_a_webhook_s_url_held_storable_for_its_place() {
    let need = |place: &str, webhook: bool| Needed {
        secret: "S".to_owned(),
        place: place.to_owned(),
        webhook,
    };
    let held = |key: &str, holding: Holding| Held {
        key: key.to_owned(),
        origin: key.to_owned(),
        holding,
    };
    let holds = [
        held("a", Holding::GithubHook(1)),
        held("b", Holding::Unstorable("no".to_owned())),
    ];
    assert!(storable(&need("a", true), &holds));
    assert!(!storable(&need("a", false), &holds));
    assert!(!storable(&need("b", true), &holds));
    assert!(!storable(&need("c", true), &holds));
}
