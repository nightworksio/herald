//! Cloudflare Workers: the Worker shim deployed by wrangler under a name of
//! the check's own, asked whether it is up and, where Discord's credentials
//! are given, to announce an app event, then deleted.

use serde_json::Value;

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::Stamp;
use crate::herald::{Given, Program};
use crate::hosts::{self, Announcing, Tree};
use crate::http::{Api, Body};
use crate::services::discord::{CHANNEL, TOKEN};

/// An API token that may edit the account's Workers scripts and read its
/// settings, as wrangler reads it.
pub(crate) const API_TOKEN: &str = "CLOUDFLARE_API_TOKEN";
/// The account the Worker is deployed to, as wrangler reads it.
pub(crate) const ACCOUNT: &str = "CLOUDFLARE_ACCOUNT_ID";

const API: &str = "https://api.cloudflare.com/client/v4";
/// The variable wrangler reads whether to send Cloudflare its usage from.
const METRICS: &str = "WRANGLER_SEND_METRICS";
/// The sections of the shipped wrangler.toml a check's Worker leaves out:
/// its crons, which would poll, and a D1 database it does not keep.
const LEFT_OUT: [&str; 2] = ["[triggers]", "[[d1_databases]]"];
/// The store a check's Worker keeps its records in.
const STORE: &str = "kind = \"durable-object\"\n";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "workers::a_deployed_worker_answers",
        needs: &[API_TOKEN, ACCOUNT],
        run: answers,
    },
    Check {
        name: "workers::a_deployed_worker_announces_an_app_event",
        needs: &[API_TOKEN, ACCOUNT, TOKEN, CHANNEL],
        run: announces,
    },
];

/// The shipped wrangler.toml for a Worker named `name`: on workers.dev,
/// less the sections [`LEFT_OUT`] names.
fn wrangler(shipped: &str, name: &str) -> String {
    let mut kept = format!("name = \"{name}\"\nworkers_dev = true\n");
    let mut dropping = false;
    let mut sectioned = false;
    for line in shipped.lines() {
        if line.starts_with('[') {
            sectioned = true;
            dropping = LEFT_OUT.contains(&line.trim());
        }
        if !dropping && (sectioned || !line.starts_with("name = ")) {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}

/// The account's API, as the token.
fn api(env: &Env) -> Result<(Api, String, Secret), Failure> {
    let token = env.secret(API_TOKEN)?;
    let account = env.var(ACCOUNT)?.to_owned();
    Ok((Api::new(API)?.bearer(token.expose())?, account, token))
}

/// A Worker deployed from the tree with `config`, named for `stamp`, its
/// address handed to `check`, deleted after whatever `check` found.
fn deployed(
    env: &Env,
    config: &str,
    check: impl FnOnce(&str, &Api, &str) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let (api, account, token) = api(env)?;
    let stamp = Stamp::new();
    let name = hosts::name(&stamp);
    let tree = Tree::of(env)?;
    let worker = tree.join("worker");
    let shipped = std::fs::read_to_string(worker.join("wrangler.toml")).map_err(|error| {
        Failure::new(format!(
            "the tree's worker/wrangler.toml could not be read: {error}"
        ))
    })?;
    let write = |file: &str, text: &str| {
        std::fs::write(worker.join(file), text)
            .map_err(|error| Failure::new(format!("worker/{file} could not be written: {error}")))
    };
    write("wrangler.toml", &wrangler(&shipped, &name))?;
    write("herald.toml", config)?;
    let deploying = Program::named(env, "wrangler")
        .run_in(
            &worker,
            &["deploy".as_ref()],
            &[
                Given::secret(&token),
                Given::Var(ACCOUNT, &account),
                Given::Var(METRICS, "false"),
            ],
        )
        .and_then(|ran| ran.succeeded("wrangler deploy"));
    let checked = deploying.and_then(|_| {
        let subdomain = api
            .get(&format!("/accounts/{account}/workers/subdomain"), &[])?
            .ok()?
            .json()?;
        let subdomain = subdomain
            .pointer("/result/subdomain")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                Failure::new("Cloudflare named no workers.dev subdomain for the account")
            })?
            .to_owned();
        check(
            &format!("https://{name}.{subdomain}.workers.dev"),
            &api,
            &account,
        )
    });
    let script = format!("/accounts/{account}/workers/scripts/{name}");
    cleaned(checked, || {
        let answer = api.send("DELETE", &script, &[("force", "true")], Body::None)?;
        ensure(answer.status == 200 || answer.status == 404, || {
            format!(
                "the Worker {name} could not be deleted: {} {}",
                answer.status,
                answer.text()
            )
        })?;
        let left = api.get(&script, &[])?;
        ensure(left.status == 404, || {
            format!("the Worker {name} is still there after it was deleted")
        })
    })
}

fn answers(env: &Env) -> Result<(), Failure> {
    deployed(env, &hosts::configured(STORE, None), |base, _, _| {
        hosts::answers(base)
    })
}

fn announces(env: &Env) -> Result<(), Failure> {
    let announcing = Announcing::of(env)?;
    let config = hosts::configured(STORE, Some(&announcing));
    deployed(env, &config, |base, api, account| {
        let name = base
            .trim_start_matches("https://")
            .split('.')
            .next()
            .unwrap_or_default();
        let secret = serde_json::json!({
            "name": announcing.discord.name(),
            "text": announcing.discord.expose(),
            "type": "secret_text",
        });
        api.send(
            "PUT",
            &format!("/accounts/{account}/workers/scripts/{name}/secrets"),
            &[],
            Body::Json(&secret),
        )?
        .ok()?;
        hosts::serves(env, base, Some(&announcing))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_s_worker_leaves_out_its_crons_and_database() {
        let shipped = "name = \"herald\"\nmain = \"worker.mjs\"\nrules = [\n  { type = \"Text\" },\n]\n\n[triggers]\ncrons = [\"*/5 * * * *\"]\n\n[vars]\nA = \"1\"\n\n[[d1_databases]]\nbinding = \"HERALD_DB\"\n\n[[durable_objects.bindings]]\nname = \"HERALD\"\n";
        assert_eq!(
            wrangler(shipped, "herald-live-x"),
            "name = \"herald-live-x\"\nworkers_dev = true\nmain = \"worker.mjs\"\nrules = [\n  { type = \"Text\" },\n]\n\n[vars]\nA = \"1\"\n\n[[durable_objects.bindings]]\nname = \"HERALD\"\n"
        );
    }
}
