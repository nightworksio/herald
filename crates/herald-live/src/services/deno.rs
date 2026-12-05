//! Deno Deploy: the release's Deno archive deployed through Deno Deploy's
//! API as an app of the check's own, its records in a `DynamoDB` table the
//! check makes, asked whether it is up and, where Discord's credentials are
//! given, to announce an app event; the app and the table are deleted after.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::Env;
use crate::events::Stamp;
use crate::hosts::{
    self, AWS_ACCESS_KEY_ID, AWS_REGION, AWS_SECRET_ACCESS_KEY, Announcing, Aws,
    STORE_ACCESS_KEY_ID, STORE_SECRET_ACCESS_KEY,
};
use crate::http::{Answer, Api, Body};
use crate::services::discord::{CHANNEL, TOKEN as DISCORD};
use crate::wait::eventually;

/// An organization access token of Deno Deploy, as its API reads it.
pub(crate) const TOKEN: &str = "HERALD_LIVE_DENO_TOKEN";
/// The variable naming the release's `herald-wasm-deno.tar.gz`, unpacked.
pub(crate) const ARCHIVE: &str = "HERALD_LIVE_DENO";

const API: &str = "https://api.deno.com/v2";
/// The module the app runs, as the archive lays it out.
const ENTRYPOINT: &str = "deno/main.ts";
/// The file the config is written to, beside the archive's own.
const CONFIG: &str = "herald.toml";
/// The variable the shim reads its config's path from.
const CONFIG_PATH: &str = "HERALD_CONFIG";
/// Where Deno Deploy lays a revision's assets.
const ASSETS: &str = "/app/src";
/// How long a revision may take to build and start.
const BUILT: Duration = Duration::from_secs(600);

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "deno::a_deployed_app_answers",
        needs: &[
            TOKEN,
            AWS_ACCESS_KEY_ID,
            AWS_SECRET_ACCESS_KEY,
            AWS_REGION,
            STORE_ACCESS_KEY_ID,
            STORE_SECRET_ACCESS_KEY,
        ],
        run: answers,
    },
    Check {
        name: "deno::a_deployed_app_announces_an_app_event",
        needs: &[
            TOKEN,
            AWS_ACCESS_KEY_ID,
            AWS_SECRET_ACCESS_KEY,
            AWS_REGION,
            STORE_ACCESS_KEY_ID,
            STORE_SECRET_ACCESS_KEY,
            DISCORD,
            CHANNEL,
        ],
        run: announces,
    },
];

fn answers(env: &Env) -> Result<(), Failure> {
    deployed(env, None)
}

fn announces(env: &Env) -> Result<(), Failure> {
    deployed(env, Some(&Announcing::of(env)?))
}

/// An app of the archive, named for a new stamp, its records in a table of
/// its name, checked to serve as `announcing` asks; the app and the table
/// are deleted after whatever the check found.
fn deployed(env: &Env, announcing: Option<&Announcing>) -> Result<(), Failure> {
    let token = env.secret(TOKEN)?;
    let api = Api::new(API)?.bearer(token.expose())?;
    let aws = Aws::of(env)?;
    let name = hosts::name(&Stamp::new());
    let config = hosts::configured(&hosts::dynamodb(&name, Some(aws.region())), announcing);
    let assets = assets(env, &config)?;
    let store_secret = env.secret(STORE_SECRET_ACCESS_KEY)?;
    let mut vars = vec![
        json!({ "key": CONFIG_PATH, "value": format!("{ASSETS}/{CONFIG}") }),
        json!({ "key": STORE_ACCESS_KEY_ID, "value": env.var(STORE_ACCESS_KEY_ID)?, "secret": true }),
        json!({ "key": store_secret.name(), "value": store_secret.expose(), "secret": true }),
    ];
    if let Some(announcing) = announcing {
        vars.push(json!({
            "key": announcing.discord.name(),
            "value": announcing.discord.expose(),
            "secret": true,
        }));
    }
    let application = json!({
        "slug": name,
        "env_vars": vars,
        "config": { "runtime": { "type": "dynamic", "entrypoint": ENTRYPOINT } },
    });
    hosts::tabled(&aws, &name, || {
        let created = api
            .send("POST", "/apps", &[], Body::Json(&application))
            .and_then(Answer::ok);
        let checked = created.and_then(|_| {
            let base = revised(&api, &name, &assets)?;
            hosts::serves(env, &base, announcing)
        });
        let path = format!("/apps/{name}");
        cleaned(checked, || {
            let deleted = api.delete(&path).and_then(|answer| {
                ensure(answer.status == 204 || answer.status == 404, || {
                    format!(
                        "the app {name} could not be deleted: {} {}",
                        answer.status,
                        answer.text()
                    )
                })
            });
            hosts::removed(&format!("the Deno Deploy app {name}"), deleted, || {
                let left = api.get(&path, &[])?;
                if left.status == 404 {
                    return Ok(false);
                }
                left.ok().map(|_| true)
            })
        })
    })
}

/// The unpacked archive [`ARCHIVE`] names, each file an asset under its
/// path, with `config` beside it.
fn assets(env: &Env, config: &str) -> Result<Value, Failure> {
    let root = PathBuf::from(env.var(ARCHIVE).map_err(|_| {
        Failure::new(format!(
            "{ARCHIVE} names no Deno archive; set it to an unpacked herald-wasm-deno.tar.gz"
        ))
    })?);
    ensure(root.join(ENTRYPOINT).is_file(), || {
        format!("{} holds no {ENTRYPOINT}", root.display())
    })?;
    let mut assets = Map::new();
    read(&root, &root, &mut assets)?;
    assets.insert(
        CONFIG.to_owned(),
        json!({ "kind": "file", "encoding": "utf-8", "content": config }),
    );
    Ok(Value::Object(assets))
}

fn read(root: &Path, directory: &Path, assets: &mut Map<String, Value>) -> Result<(), Failure> {
    let failed = |error: std::io::Error| {
        Failure::new(format!(
            "{} could not be read: {error}",
            directory.display()
        ))
    };
    for entry in std::fs::read_dir(directory).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        if path.is_dir() {
            read(root, &path, assets)?;
            continue;
        }
        let key = path
            .strip_prefix(root)
            .map_err(|_| Failure::new(format!("{} is outside {}", path.display(), root.display())))?
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let bytes = std::fs::read(&path).map_err(failed)?;
        assets.insert(
            key,
            json!({ "kind": "file", "encoding": "base64", "content": STANDARD.encode(bytes) }),
        );
    }
    Ok(())
}

/// The address a new revision of the app `name` serves `assets` at, once
/// it is built and started.
fn revised(api: &Api, name: &str, assets: &Value) -> Result<String, Failure> {
    let revision = api
        .send(
            "POST",
            &format!("/apps/{name}/deploy"),
            &[],
            Body::Json(&json!({ "assets": assets })),
        )?
        .ok()?
        .json()?;
    let id = revision
        .pointer("/id")
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::new("Deno Deploy named no revision"))?
        .to_owned();
    let path = format!("/revisions/{id}");
    let built = eventually(
        BUILT,
        &format!("the revision {id} built and started"),
        || {
            let revision = api.get(&path, &[])?.ok()?.json()?;
            let status = revision
                .pointer("/status")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            match status.as_deref() {
                Some("succeeded") => Ok(Some(revision)),
                Some("failed" | "skipped") => Err(Failure::new(format!(
                    "the revision {id} did not start: {} {}",
                    revision.pointer("/failure_reason").unwrap_or(&Value::Null),
                    revision.pointer("/failure_detail").unwrap_or(&Value::Null)
                ))),
                _ => Ok(None),
            }
        },
    )?;
    built
        .pointer("/timelines/0/hostnames/0")
        .and_then(Value::as_str)
        .map(|host| format!("https://{host}"))
        .ok_or_else(|| Failure::new(format!("the revision {id} serves at no hostname")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_is_read_as_assets_beside_the_config() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("deno")).unwrap();
        std::fs::write(root.path().join(ENTRYPOINT), "main").unwrap();
        std::fs::create_dir_all(root.path().join("pkg")).unwrap();
        std::fs::write(
            root.path().join("pkg/herald_wasm_bg.wasm"),
            [0, 97, 115, 109],
        )
        .unwrap();
        let env = Env::of([(
            ARCHIVE.to_owned(),
            root.path().to_string_lossy().into_owned(),
        )]);
        let assets = assets(&env, "version = 1\n").unwrap();
        assert_eq!(assets["deno/main.ts"]["content"], "bWFpbg==");
        assert_eq!(assets["pkg/herald_wasm_bg.wasm"]["content"], "AGFzbQ==");
        assert_eq!(assets["herald.toml"]["content"], "version = 1\n");
        assert_eq!(assets["herald.toml"]["encoding"], "utf-8");
    }

    #[test]
    fn without_an_archive_no_app_is_deployed() {
        assert_eq!(
            assets(&Env::of([]), "").err(),
            Some(Failure::new(
                "HERALD_LIVE_DENO names no Deno archive; set it to an unpacked herald-wasm-deno.tar.gz"
            ))
        );
    }
}
