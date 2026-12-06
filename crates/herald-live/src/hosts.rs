//! What every serverless host's check shares: the deploy tree under test
//! copied to a directory of the check's own, the name and config it is
//! deployed with, what a deployed herald must answer, and the AWS account
//! a check makes its `DynamoDB` table and other resources in.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::check::{Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::Stamp;
use crate::herald::{Given, Herald, Place, Program, Ran};
use crate::http::{Api, Body};
use crate::services::discord::{Bot, CHANNEL, TOKEN};
use crate::wait::{SETTLE, eventually};

/// The variable naming the `deploy/` tree under test, its `pkg/` holding
/// the wasm module the release ships.
pub(crate) const DEPLOY: &str = "HERALD_LIVE_DEPLOY";
/// The directories of the deploy tree no host is deployed with.
const LEFT_OUT: [&str; 2] = ["tests", "node_modules"];
/// Where herald answers whether it is up.
pub(crate) const HEALTH: &str = "/healthz";
/// What herald answers there where it is up.
pub(crate) const UP: &str = "herald is up";
/// The project the app's events are of.
const PROJECT: &str = "herald-live";
/// The app the checks announce as.
const APP: &str = "live";

/// The access key's id the checks make and delete their AWS resources with.
pub(crate) const AWS_ACCESS_KEY_ID: &str = "HERALD_LIVE_AWS_ACCESS_KEY_ID";
/// Its secret access key.
pub(crate) const AWS_SECRET_ACCESS_KEY: &str = "HERALD_LIVE_AWS_SECRET_ACCESS_KEY";
/// The region the checks make their AWS resources in, such as `eu-west-1`.
pub(crate) const AWS_REGION: &str = "HERALD_LIVE_AWS_REGION";
/// The access key's id a herald deployed outside AWS reads and writes its
/// `DynamoDB` table with.
pub(crate) const STORE_ACCESS_KEY_ID: &str = "HERALD_LIVE_DYNAMODB_ACCESS_KEY_ID";
/// Its secret access key.
pub(crate) const STORE_SECRET_ACCESS_KEY: &str = "HERALD_LIVE_DYNAMODB_SECRET_ACCESS_KEY";
/// The settings the AWS CLI and SAM are run with beside the account: no
/// pager, no instance metadata, and no usage sent to AWS.
const AWS_QUIET: [(&str, &str); 3] = [
    ("AWS_PAGER", ""),
    ("AWS_EC2_METADATA_DISABLED", "true"),
    ("SAM_CLI_TELEMETRY", "0"),
];
/// The key schema of herald's `dynamodb` store: the string partition key
/// `directory` and the string sort key `name`.
const KEYED: [&str; 6] = [
    "--attribute-definitions",
    "AttributeName=directory,AttributeType=S",
    "AttributeName=name,AttributeType=S",
    "--key-schema",
    "AttributeName=directory,KeyType=HASH",
    "AttributeName=name,KeyType=RANGE",
];

/// The deploy tree, copied into a new directory of the check's own.
pub(crate) struct Tree {
    directory: tempfile::TempDir,
}

impl Tree {
    /// A copy of the tree [`DEPLOY`] names.
    pub(crate) fn of(env: &Env) -> Result<Self, Failure> {
        let from = PathBuf::from(env.var(DEPLOY).map_err(|_| {
            Failure::new(format!(
                "{DEPLOY} names no deploy tree; set it to a deploy/ directory whose pkg/ holds the wasm module under test"
            ))
        })?);
        ensure(from.join("pkg").is_dir(), || {
            format!(
                "{} holds no pkg/: build it or unpack a release's",
                from.display()
            )
        })?;
        let directory = tempfile::tempdir()
            .map_err(|error| Failure::new(format!("no directory could be made: {error}")))?;
        copied(&from, directory.path())?;
        Ok(Self { directory })
    }

    /// The copy's directory `name`.
    pub(crate) fn join(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }
}

fn copied(from: &Path, to: &Path) -> Result<(), Failure> {
    let failed = |error: std::io::Error| {
        Failure::new(format!("{} could not be copied: {error}", from.display()))
    };
    std::fs::create_dir_all(to).map_err(failed)?;
    for entry in std::fs::read_dir(from).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name();
        if LEFT_OUT.iter().any(|left| name == *left) {
            continue;
        }
        let path = entry.path();
        if entry.file_type().map_err(failed)?.is_dir() {
            copied(&path, &to.join(&name))?;
        } else {
            std::fs::copy(&path, to.join(&name)).map_err(failed)?;
        }
    }
    Ok(())
}

/// The name of a check's deployment and of everything made for it.
pub(crate) fn name(stamp: &Stamp) -> String {
    format!("herald-live-{}", stamp.word())
}

/// What a check that announces gives its deployment: the app and route its
/// config holds, Discord's token as the host's secret, and the app's token
/// the event is sent with.
pub(crate) struct Announcing {
    pub(crate) discord: Secret,
    token: Secret,
    hash: String,
    channel: String,
}

impl Announcing {
    /// A new app token, made by the herald under test, and Discord's bot
    /// token and channel.
    pub(crate) fn of(env: &Env) -> Result<Self, Failure> {
        let (token, hash) = app_token(&Herald::of(env)?)?;
        Ok(Self {
            discord: env.secret(TOKEN)?,
            token,
            hash,
            channel: env.var(CHANNEL)?.to_owned(),
        })
    }
}

/// A config keeping records in `store`, announcing the app's events where
/// `announcing` is given.
pub(crate) fn configured(store: &str, announcing: Option<&Announcing>) -> String {
    config(
        store,
        announcing.map(|announcing| (announcing.hash.as_str(), announcing.channel.as_str())),
    )
}

/// That herald deployed at `base` says it is up and, where `announcing` is
/// given, announces an app event.
pub(crate) fn serves(
    env: &Env,
    base: &str,
    announcing: Option<&Announcing>,
) -> Result<(), Failure> {
    answers(base)?;
    announcing.map_or(Ok(()), |announcing| announces(env, base, &announcing.token))
}

/// That `what` is gone once `deleted` ran: `left` asks the host whether it
/// is still there, and a delete that failed fails only where it is.
pub(crate) fn removed(
    what: &str,
    deleted: Result<(), Failure>,
    left: impl FnOnce() -> Result<bool, Failure>,
) -> Result<(), Failure> {
    if !left()? {
        return Ok(());
    }
    Err(Failure::new(match deleted {
        Ok(()) => format!("{what} is still there after it was deleted"),
        Err(failed) => format!("{what} is still there: {failed}"),
    }))
}

/// `args` as a program is given them.
pub(crate) fn words<'a>(args: &[&'a str]) -> Vec<&'a OsStr> {
    args.iter().map(|&arg| OsStr::new(arg)).collect()
}

/// The AWS account the checks make their resources in, through the AWS CLI
/// and SAM, each run in a directory of the account's own unless given one.
pub(crate) struct Aws {
    key_id: String,
    secret: Secret,
    region: String,
    cli: Program,
    sam: Program,
    directory: TempDir,
}

impl Aws {
    pub(crate) fn of(env: &Env) -> Result<Self, Failure> {
        Ok(Self {
            key_id: env.var(AWS_ACCESS_KEY_ID)?.to_owned(),
            secret: env.secret(AWS_SECRET_ACCESS_KEY)?,
            region: env.var(AWS_REGION)?.to_owned(),
            cli: Program::named(env, "aws"),
            sam: Program::named(env, "sam"),
            directory: tempfile::tempdir()
                .map_err(|error| Failure::new(format!("no directory could be made: {error}")))?,
        })
    }

    pub(crate) fn region(&self) -> &str {
        &self.region
    }

    /// The AWS CLI run with `args`.
    pub(crate) fn cli(&self, args: &[&str]) -> Result<Ran, Failure> {
        self.run(&self.cli, self.directory.path(), args)
    }

    /// SAM run in `directory` with `args`, in the account's region.
    pub(crate) fn sam(&self, directory: &Path, args: &[&str]) -> Result<Ran, Failure> {
        let mut all = args.to_vec();
        all.extend(["--region", self.region.as_str()]);
        self.run(&self.sam, directory, &all)
    }

    fn run(&self, program: &Program, directory: &Path, args: &[&str]) -> Result<Ran, Failure> {
        let mut given = vec![
            Given::Var("AWS_ACCESS_KEY_ID", &self.key_id),
            Given::Secret("AWS_SECRET_ACCESS_KEY", &self.secret),
            Given::Var("AWS_REGION", &self.region),
        ];
        given.extend(
            AWS_QUIET
                .iter()
                .map(|&(name, value)| Given::Var(name, value)),
        );
        program.run_in(directory, &words(args), &given)
    }
}

/// What `check` finds with a `DynamoDB` table `name` of the check's own, keyed
/// as herald's `dynamodb` store reads it; the table is deleted after
/// whatever `check` found.
pub(crate) fn tabled<T>(
    aws: &Aws,
    name: &str,
    check: impl FnOnce() -> Result<T, Failure>,
) -> Result<T, Failure> {
    let mut create = vec!["dynamodb", "create-table", "--table-name", name];
    create.extend(KEYED);
    create.extend(["--billing-mode", "PAY_PER_REQUEST"]);
    let made = aws
        .cli(&create)
        .and_then(|ran| ran.succeeded("aws dynamodb create-table"))
        .and_then(|_| aws.cli(&["dynamodb", "wait", "table-exists", "--table-name", name]))
        .and_then(|ran| ran.succeeded("aws dynamodb wait table-exists"));
    cleaned(made.and_then(|_| check()), || {
        let deleted = aws
            .cli(&["dynamodb", "delete-table", "--table-name", name])
            .and_then(|ran| ran.succeeded("aws dynamodb delete-table"))
            .map(drop);
        removed(&format!("the DynamoDB table {name}"), deleted, || {
            Ok(!aws
                .cli(&["dynamodb", "wait", "table-not-exists", "--table-name", name])?
                .passed())
        })
    })
}

/// herald's `dynamodb` store in the table `table`: reached in `outside`'s
/// region with the store's own access key where herald runs outside AWS,
/// and with its function's role and region where `outside` is `None`.
pub(crate) fn dynamodb(table: &str, outside: Option<&str>) -> String {
    let reached = outside.map_or_else(String::new, |region| {
        format!(
            "region = \"{region}\"\naccess_key_id = {{ secret = \"{STORE_ACCESS_KEY_ID}\" }}\nsecret_access_key = {{ secret = \"{STORE_SECRET_ACCESS_KEY}\" }}\n"
        )
    });
    format!("kind = \"dynamodb\"\ntable = \"{table}\"\n{reached}")
}

/// A token the app's events are announced with, made by herald itself,
/// and the hash the config keeps of it.
fn app_token(herald: &Herald) -> Result<(Secret, String), Failure> {
    let place = Place::new("version = 1\n")?;
    let made = herald
        .run(&place, &["token", "new", "--app", APP], &[])?
        .succeeded("herald token new")?;
    let token = made.out.lines().find_map(|line| {
        line.split_once("'s token: ")
            .map(|(_, token)| token.trim().to_owned())
    });
    let hash = made
        .out
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("tokens = [\"")
                .and_then(|rest| rest.strip_suffix("\"]"))
        })
        .map(ToOwned::to_owned);
    match (token, hash) {
        (Some(token), Some(hash)) => Ok((Secret::made("HERALD_LIVE_APP_TOKEN", token), hash)),
        _ => Err(Failure::new("herald token new printed no token and hash")),
    }
}

/// A config keeping records in `store`, with an app announcing to Discord's
/// channel `channel` where the app's token hash is given.
fn config(store: &str, app: Option<(&str, &str)>) -> String {
    let announcing = app.map_or_else(String::new, |(hash, channel)| {
        format!(
            r#"
[destinations.discord]
kind = "discord"
token = {{ secret = "{TOKEN}" }}

[apps.{APP}]
projects = ["{PROJECT}"]
tokens = ["{hash}"]

[templates.live]
title = "{{{{ event.title }}}}"
body = "{{{{ event.body }}}}"

[[routes]]
id = "live-host"
sources = ["{APP}"]
destination = "discord"
channel = "{channel}"
template = "live"
private = true
"#
        )
    });
    format!("version = 1\n\n[store]\n{store}{announcing}")
}

/// That herald deployed at `base` says it is up.
pub(crate) fn answers(base: &str) -> Result<(), Failure> {
    let api = Api::new(base)?;
    eventually(SETTLE, &format!("{UP} at {base}{HEALTH}"), || {
        let answer = api.get(HEALTH, &[])?;
        Ok((answer.status == 200 && answer.text().contains(UP)).then_some(()))
    })
}

/// That herald deployed at `base` takes an app event with `token` and
/// announces it to the Discord channel, read back as the bot; the post is
/// deleted after.
fn announces(env: &Env, base: &str, token: &Secret) -> Result<(), Failure> {
    let (bot, _) = Bot::of(env)?;
    let stamp = Stamp::new();
    let word = stamp.word();
    let event = json!({
        "id": word,
        "project": PROJECT,
        "title": word,
        "body": format!("{word} was announced through a deployed herald."),
    });
    let answer = Api::new(base)?
        .bearer(token.expose())?
        .send(
            "POST",
            &format!("/api/projects/{PROJECT}/events"),
            &[],
            Body::Json(&event),
        )?
        .ok()?;
    ensure(answer.status == 202, || {
        format!(
            "the deployed herald answered {} to the app event: {}",
            answer.status,
            answer.text()
        )
    })?;
    let post = bot.posted(&stamp, "the app event's post", |message| {
        message.pointer("/embeds/0/title").and_then(Value::as_str) == Some(word.as_str())
    })?;
    let id = post
        .pointer("/id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    bot.delete(&bot.channel, &id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_config_without_an_app_keeps_only_its_store() {
        assert_eq!(
            config("kind = \"markers\"\n", None),
            "version = 1\n\n[store]\nkind = \"markers\"\n"
        );
    }

    #[test]
    fn a_config_with_an_app_routes_it_to_discord() {
        let config = config("kind = \"markers\"\n", Some(("sha256:00", "123")));
        assert!(config.contains("tokens = [\"sha256:00\"]"));
        assert!(config.contains("channel = \"123\""));
        assert!(config.contains("sources = [\"live\"]"));
    }

    #[test]
    fn a_store_outside_aws_names_its_region_and_key() {
        assert_eq!(
            dynamodb("t", Some("eu-west-1")),
            "kind = \"dynamodb\"\ntable = \"t\"\nregion = \"eu-west-1\"\naccess_key_id = { secret = \"HERALD_LIVE_DYNAMODB_ACCESS_KEY_ID\" }\nsecret_access_key = { secret = \"HERALD_LIVE_DYNAMODB_SECRET_ACCESS_KEY\" }\n"
        );
        assert_eq!(dynamodb("t", None), "kind = \"dynamodb\"\ntable = \"t\"\n");
    }

    #[test]
    fn a_thing_left_after_its_delete_fails_the_cleanup() {
        assert_eq!(
            removed("it", Err(Failure::new("refused")), || Ok(false)),
            Ok(())
        );
        assert_eq!(
            removed("it", Ok(()), || Ok(true)),
            Err(Failure::new("it is still there after it was deleted"))
        );
        assert_eq!(
            removed("it", Err(Failure::new("refused")), || Ok(true)),
            Err(Failure::new("it is still there: refused"))
        );
    }

    #[test]
    fn a_tree_is_copied_less_its_tests() {
        let from = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(from.path().join("pkg")).unwrap();
        std::fs::write(from.path().join("pkg/module.wasm"), "wasm").unwrap();
        std::fs::create_dir_all(from.path().join("tests")).unwrap();
        std::fs::write(from.path().join("tests/a.mjs"), "test").unwrap();
        let env = Env::of([(
            DEPLOY.to_owned(),
            from.path().to_string_lossy().into_owned(),
        )]);
        let tree = Tree::of(&env).unwrap();
        assert_eq!(
            std::fs::read_to_string(tree.join("pkg/module.wasm")).unwrap(),
            "wasm"
        );
        assert!(!tree.join("tests").exists());
    }
}
