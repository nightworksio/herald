//! Codeberg, or another Forgejo: herald's records kept on a branch of a
//! repository that starts empty, a release of a second repository
//! announced once and a second run sending nothing; both repositories made
//! for the check and deleted after.

use serde_json::{Value, json};

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::{STORE_KEY, Stamp, notes};
use crate::herald::{Given, Herald, Place};
use crate::http::{Api, Body};
use crate::records;
use crate::services::discord::{self, Bot, CHANNEL, TOKEN as DISCORD_TOKEN};

/// An access token of the account the checks' repositories are made under,
/// scope `write:repository`: it makes and deletes them and their releases,
/// and herald's store and source use it.
pub(crate) const TOKEN: &str = "HERALD_LIVE_FORGEJO_TOKEN";
/// The instance's web root, Codeberg's where unset.
pub(crate) const URL: &str = "HERALD_LIVE_FORGEJO_URL";

const CODEBERG: &str = "https://codeberg.org";
/// The branch the store keeps its records on where its config names none.
const BRANCH: &str = "herald-state";

pub(crate) const CHECKS: &[Check] = &[Check {
    name: "forgejo::a_branch_store_starts_in_an_empty_repository_and_announces_a_release_once",
    needs: &[TOKEN, DISCORD_TOKEN, CHANNEL],
    run: announced_once,
}];

/// The instance's API, as the token.
struct Forgejo {
    api: Api,
    base: String,
    token: Secret,
}

/// A repository as the API describes it.
struct Repository {
    path: String,
    default_branch: String,
}

impl Forgejo {
    fn of(env: &Env) -> Result<Self, Failure> {
        let token = env.secret(TOKEN)?;
        let root = env.optional(URL).unwrap_or(CODEBERG).trim_end_matches('/');
        let base = format!("{root}/api/v1");
        Ok(Self {
            api: Api::new(&base)?.header("authorization", &format!("token {}", token.expose()))?,
            base,
            token,
        })
    }

    fn send(&self, method: &str, path: &str, body: &Value) -> Result<Value, Failure> {
        self.api
            .send(method, path, &[], Body::Json(body))?
            .ok()?
            .json()
    }

    /// A private repository of the token's account named `name`, holding
    /// one commit where `initialised`, else empty.
    fn made(&self, name: &str, initialised: bool) -> Result<Repository, Failure> {
        let made = self.send(
            "POST",
            "/user/repos",
            &json!({ "name": name, "private": true, "auto_init": initialised }),
        )?;
        Repository::of(&made)
    }

    /// The repository `path` deleted; one already gone is no failure.
    fn delete(&self, path: &str) -> Result<(), Failure> {
        let answer = self.api.delete(&format!("/repos/{path}"))?;
        if answer.status == 404 {
            return Ok(());
        }
        answer.ok().map(|_| ())
    }
}

impl Repository {
    fn of(repository: &Value) -> Result<Self, Failure> {
        let text = |field: &str| {
            repository
                .get(field)
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .ok_or_else(|| {
                    Failure::new(format!("Forgejo described a repository with no {field}"))
                })
        };
        Ok(Self {
            path: text("full_name")?,
            default_branch: text("default_branch")?,
        })
    }
}

/// A config keeping records on `store`'s default store branch and
/// announcing `source`'s releases to the Discord channel, both as the
/// token.
fn config(forgejo: &Forgejo, (store, source): (&str, &str), route: &str, channel: &str) -> String {
    let head = format!(
        r#"[store]
kind = "forgejo-branch"
api = "{api}"
repository = "{store}"
token = {{ secret = "{TOKEN}" }}
key = {{ secret = "{STORE_KEY}" }}

[sources.live]
kind = "forgejo"
api = "{api}"
repository = "{source}"
token = {{ secret = "{TOKEN}" }}
"#,
        api = forgejo.base,
    );
    discord::config_over(&head, route, channel, discord::PRIVATE)
}

/// `herald announce --from forgejo --release <tag>`, as a Forgejo Actions
/// run of `source` would run it.
fn announce(
    herald: &Herald,
    place: &Place,
    (forgejo, source): (&Forgejo, &str),
    (tag, secrets): (&str, &[&Secret]),
) -> Result<String, Failure> {
    let mut given = vec![
        Given::Var("GITHUB_REPOSITORY", source),
        Given::Var("GITHUB_API_URL", &forgejo.base),
        Given::secret(&forgejo.token),
    ];
    given.extend(secrets.iter().map(|secret| Given::secret(secret)));
    herald
        .run(
            place,
            &["announce", "--from", "forgejo", "--release", tag],
            &given,
        )?
        .succeeded(&format!("announcing {tag} from Forgejo"))
        .map(|ran| ran.out)
}

/// A release of `source` announced twice by a store in the empty `store`:
/// the first run posting it and making the store's branch, the second
/// sending nothing.
fn twice(
    env: &Env,
    forgejo: &Forgejo,
    (stamp, source, store): (&Stamp, &Repository, &Repository),
) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (bot, discord) = Bot::of(env)?;
    let word = stamp.word();
    let tag = stamp.tag();
    forgejo.send(
        "POST",
        &format!("/repos/{}/releases", source.path),
        &json!({ "tag_name": tag, "target_commitish": source.default_branch, "name": word, "body": notes("Line", 1) }),
    )?;
    let key = Secret::made(STORE_KEY, format!("{word}-store"));
    let place = Place::new(&config(
        forgejo,
        (&store.path, &source.path),
        &word,
        &bot.channel,
    ))?;
    let secrets = [&discord, &key];
    bot.once(
        (stamp, &word),
        || announce(&herald, &place, (forgejo, &source.path), (&tag, &secrets)),
        || {
            let tree = forgejo
                .api
                .get(
                    &format!("/repos/{}/git/trees/{BRANCH}", store.path),
                    &[("recursive", "true")],
                )?
                .ok()?
                .json()?;
            ensure(
                tree.pointer("/tree")
                    .and_then(Value::as_array)
                    .is_some_and(|files| records::kept(files)),
                || format!("the branch {BRANCH} of {} holds no record", store.path),
            )
        },
    )
}

fn announced_once(env: &Env) -> Result<(), Failure> {
    let forgejo = Forgejo::of(env)?;
    let stamp = Stamp::new();
    let name = format!("herald-live-{}", stamp.word());
    let source = forgejo.made(&name, true)?;
    let checked = forgejo
        .made(&format!("{name}-state"), false)
        .and_then(|store| {
            let checked = twice(env, &forgejo, (&stamp, &source, &store));
            cleaned(checked, || forgejo.delete(&store.path))
        });
    cleaned(checked, || forgejo.delete(&source.path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_read_from_its_description() {
        let repository = Repository::of(&json!({
            "full_name": "owner/herald-live-1",
            "default_branch": "main",
        }))
        .unwrap();
        assert_eq!(repository.path, "owner/herald-live-1");
        assert_eq!(repository.default_branch, "main");
        assert!(Repository::of(&json!({ "full_name": "owner/x" })).is_err());
    }
}
