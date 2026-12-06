//! GitLab.com, or a self-managed GitLab: herald's records kept on a branch
//! of a project, a release of the test project announced once and a second
//! run sending nothing, in a project that holds history and in an empty one.

use serde_json::{Value, json};

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::{STORE_KEY, Stamp, notes};
use crate::herald::{Given, Herald, Place};
use crate::http::{Api, Body};
use crate::services::discord::{self, Bot, CHANNEL, TOKEN as DISCORD_TOKEN};

/// A project access token of the test project, role Maintainer, scope
/// `api`: it creates and deletes the project's releases, tags and branches,
/// and herald's store and source use it.
pub(crate) const TOKEN: &str = "HERALD_LIVE_GITLAB_TOKEN";
/// The test project, by its full path, such as `owner/herald-live`.
pub(crate) const PROJECT: &str = "HERALD_LIVE_GITLAB_PROJECT";
/// A group access token of [`GROUP`], role Owner, scope `api`: it creates
/// and deletes the empty projects, and herald's store there uses it.
pub(crate) const GROUP_TOKEN: &str = "HERALD_LIVE_GITLAB_GROUP_TOKEN";
/// A group of the checks' own, by its full path, the empty projects are
/// made in.
pub(crate) const GROUP: &str = "HERALD_LIVE_GITLAB_GROUP";
/// The instance's web root, GitLab.com's where unset.
pub(crate) const URL: &str = "HERALD_LIVE_GITLAB_URL";

const GITLAB: &str = "https://gitlab.com";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "gitlab::a_branch_store_announces_a_release_once",
        needs: &[TOKEN, PROJECT, DISCORD_TOKEN, CHANNEL],
        run: announced_once,
    },
    Check {
        name: "gitlab::a_branch_store_starts_in_an_empty_project",
        needs: &[TOKEN, PROJECT, GROUP_TOKEN, GROUP, DISCORD_TOKEN, CHANNEL],
        run: empty_project,
    },
];

/// The instance's REST API, as the token.
struct Gitlab {
    api: Api,
    base: String,
    token: Secret,
}

/// A project as the API describes it.
struct Project {
    id: String,
    path: String,
    name: String,
    page: String,
    default_branch: Option<String>,
}

impl Gitlab {
    /// The API as the token `name`.
    fn of(env: &Env, name: &'static str) -> Result<Self, Failure> {
        let token = env.secret(name)?;
        let root = env.optional(URL).unwrap_or(GITLAB).trim_end_matches('/');
        let base = format!("{root}/api/v4");
        Ok(Self {
            api: Api::new(&base)?.header("private-token", token.expose())?,
            base,
            token,
        })
    }

    fn project(&self, path: &str) -> Result<Project, Failure> {
        let encoded = path.replace('/', "%2F");
        let project = self
            .api
            .get(&format!("/projects/{encoded}"), &[])?
            .ok()?
            .json()?;
        Project::of(&project)
    }

    fn send(&self, method: &str, path: &str, body: &Value) -> Result<Value, Failure> {
        self.api
            .send(method, path, &[], Body::Json(body))?
            .ok()?
            .json()
    }

    /// `path` deleted; one already gone is no failure.
    fn delete(&self, path: &str) -> Result<(), Failure> {
        let answer = self.api.delete(path)?;
        if answer.status == 404 {
            return Ok(());
        }
        answer.ok().map(|_| ())
    }
}

impl Project {
    fn of(project: &Value) -> Result<Self, Failure> {
        let text = |field: &str| {
            project
                .get(field)
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .ok_or_else(|| Failure::new(format!("GitLab described a project with no {field}")))
        };
        Ok(Self {
            id: project
                .pointer("/id")
                .and_then(Value::as_u64)
                .map(|id| id.to_string())
                .ok_or_else(|| Failure::new("GitLab described a project with no id"))?,
            path: text("path_with_namespace")?,
            name: text("path")?,
            page: text("web_url")?,
            default_branch: project
                .pointer("/default_branch")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
        })
    }
}

/// A config keeping records on `branch` of `store`'s project, as its
/// token, announcing `source`'s releases to the Discord channel.
fn config(
    (store, branch): ((&Gitlab, &Project), &str),
    source: (&Gitlab, &Project),
    route: &str,
    channel: &str,
) -> String {
    let head = format!(
        r#"[store]
kind = "gitlab-branch"
api = "{api}"
repository = "{store}"
branch = "{branch}"
token = {{ secret = "{store_token}" }}
key = {{ secret = "{STORE_KEY}" }}

[sources.live]
kind = "gitlab"
api = "{api}"
repository = "{source}"
token = {{ secret = "{source_token}" }}
"#,
        api = source.0.base,
        store = store.1.path,
        store_token = store.0.token.name(),
        source = source.1.path,
        source_token = source.0.token.name(),
    );
    discord::config_over(&head, route, channel, discord::PRIVATE)
}

/// `herald announce --from gitlab --release <tag>`, as a pipeline of
/// `source` would run it.
fn announce(
    herald: &Herald,
    place: &Place,
    gitlab: &Gitlab,
    source: &Project,
    (tag, secrets): (&str, &[&Secret]),
) -> Result<String, Failure> {
    let mut given = vec![
        Given::Var("GITLAB_CI", "true"),
        Given::Var("CI_PROJECT_ID", &source.id),
        Given::Var("CI_PROJECT_NAME", &source.name),
        Given::Var("CI_PROJECT_PATH", &source.path),
        Given::Var("CI_PROJECT_URL", &source.page),
        Given::Var("CI_API_V4_URL", &gitlab.base),
        Given::secret(&gitlab.token),
    ];
    given.extend(secrets.iter().map(|secret| Given::secret(secret)));
    herald
        .run(
            place,
            &["announce", "--from", "gitlab", "--release", tag],
            &given,
        )?
        .succeeded(&format!("announcing {tag} from GitLab"))
        .map(|ran| ran.out)
}

/// A release in the source project, announced twice by a store on a new
/// branch of the store project: the first run posting it, the second
/// sending nothing; the store's branch holding its records between.
fn twice(
    env: &Env,
    source: (&Gitlab, &Project),
    store: (&Gitlab, &Project),
) -> Result<(), Failure> {
    let (gitlab, project) = source;
    let herald = Herald::of(env)?;
    let (bot, discord) = Bot::of(env)?;
    let stamp = Stamp::new();
    let word = stamp.word();
    let tag = stamp.tag();
    let reference = project
        .default_branch
        .clone()
        .ok_or_else(|| Failure::new(format!("{} has no default branch to tag", project.path)))?;
    gitlab.send(
        "POST",
        &format!("/projects/{}/releases", project.id),
        &json!({ "tag_name": tag, "ref": reference, "name": word, "description": notes("Line", 1) }),
    )?;
    let branch = format!("herald-state-{word}");
    let key = Secret::made(STORE_KEY, format!("{word}-store"));
    let place = Place::new(&config((store, &branch), source, &word, &bot.channel))?;
    let mut secrets = vec![&discord, &key];
    if store.0.token.name() != gitlab.token.name() {
        secrets.push(&store.0.token);
    }
    let checked = bot.once(
        (&stamp, &word),
        || announce(&herald, &place, gitlab, project, (&tag, &secrets)),
        || {
            let (keeper, kept) = store;
            keeper
                .api
                .get(
                    &format!("/projects/{}/repository/branches/{branch}", kept.id),
                    &[],
                )?
                .ok()?;
            let tree = keeper
                .api
                .get(
                    &format!("/projects/{}/repository/tree", kept.id),
                    &[
                        ("ref", &branch),
                        ("recursive", "true"),
                        ("pagination", "keyset"),
                        ("per_page", "100"),
                    ],
                )?
                .ok()?
                .json()?;
            ensure(
                tree.as_array().is_some_and(|files| !files.is_empty()),
                || format!("the branch {branch} of {} holds no record", kept.path),
            )
        },
    );
    cleaned(checked, || {
        gitlab.delete(&format!("/projects/{}/releases/{tag}", project.id))?;
        gitlab.delete(&format!("/projects/{}/repository/tags/{tag}", project.id))?;
        store.0.delete(&format!(
            "/projects/{}/repository/branches/{branch}",
            store.1.id
        ))
    })
}

fn announced_once(env: &Env) -> Result<(), Failure> {
    let gitlab = Gitlab::of(env, TOKEN)?;
    let project = gitlab.project(env.var(PROJECT)?)?;
    twice(env, (&gitlab, &project), (&gitlab, &project))
}

fn empty_project(env: &Env) -> Result<(), Failure> {
    let gitlab = Gitlab::of(env, TOKEN)?;
    let source = gitlab.project(env.var(PROJECT)?)?;
    let keeper = Gitlab::of(env, GROUP_TOKEN)?;
    let group = env.var(GROUP)?;
    let found = keeper
        .api
        .get(&format!("/groups/{}", group.replace('/', "%2F")), &[])?
        .ok()?
        .json()?;
    let namespace = found
        .pointer("/id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Failure::new(format!("GitLab described the group {group} with no id")))?;
    let name = format!("herald-live-{}", Stamp::new().word());
    let made = keeper.send(
        "POST",
        "/projects",
        &json!({ "name": name, "path": name, "namespace_id": namespace, "visibility": "private", "initialize_with_readme": false }),
    )?;
    let empty = Project::of(&made)?;
    let checked = ensure(
        made.pointer("/empty_repo").and_then(Value::as_bool) == Some(true),
        || format!("the new project {} is not empty", empty.path),
    )
    .and_then(|()| twice(env, (&gitlab, &source), (&keeper, &empty)));
    cleaned(checked, || {
        keeper.delete(&format!("/projects/{}", empty.id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_read_from_its_description() {
        let project = Project::of(&json!({
            "id": 7,
            "path_with_namespace": "owner/herald-live",
            "path": "herald-live",
            "web_url": "https://gitlab.com/owner/herald-live",
            "default_branch": "main",
        }))
        .unwrap();
        assert_eq!(project.id, "7");
        assert_eq!(project.path, "owner/herald-live");
        assert_eq!(project.default_branch.as_deref(), Some("main"));
        assert!(Project::of(&json!({ "id": 7 })).is_err());
    }
}
