//! Spin on Fermyon Cloud: the release's Spin component deployed by
//! `spin cloud` with the release's spin.toml as an app of the check's own,
//! its records in a `SQLite` database linked to it, asked whether it is up;
//! the app and the database are deleted after.

use serde_json::Value;

use crate::check::{Check, Failure, cleaned};
use crate::env::Env;
use crate::events::Stamp;
use crate::herald::{Given, Program};
use crate::hosts::{self, Tree};
use crate::http::Api;

/// A Fermyon Cloud personal access token.
pub(crate) const TOKEN: &str = "HERALD_LIVE_FERMYON_TOKEN";
/// The variable naming the release's `herald-component-spin.wasm`.
pub(crate) const COMPONENT: &str = "HERALD_LIVE_SPIN_COMPONENT";

const API: &str = "https://cloud.fermyon.com";
/// The variable the cloud plugin reads a personal access token from.
const AUTH_TOKEN: &str = "SPIN_AUTH_TOKEN";
/// The variable naming the directory the cloud plugin keeps its login in.
const CONFIG_HOME: &str = "XDG_CONFIG_HOME";
/// What `spin cloud deploy` prints before the app's address.
const VIEW: &str = "View application:";
/// The component's file, beside the tree's `spin/`.
const SOURCE: &str = "herald-component-spin.wasm";
/// The `SQLite` database the shipped spin.toml names.
const DATABASE: &str = "default";
/// The store the app keeps its records in.
const STORE: &str = "kind = \"sqlite\"\n";

pub(crate) const CHECKS: &[Check] = &[Check {
    name: "spin::a_deployed_app_answers",
    needs: &[TOKEN],
    run: answers,
}];

/// The shipped spin.toml for an app named `name` running the component at
/// [`SOURCE`].
fn manifest(shipped: &str, name: &str) -> String {
    shipped
        .lines()
        .map(|line| {
            if line.starts_with("name = ") {
                format!("name = \"{name}\"")
            } else if line.starts_with("source = ") {
                format!("source = \"../{SOURCE}\"")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// The app's address, as `spin cloud deploy` printed it in `out`.
fn address(out: &str) -> Result<String, Failure> {
    out.lines()
        .find_map(|line| line.trim().strip_prefix(VIEW))
        .map(|address| address.trim().to_owned())
        .ok_or_else(|| Failure::new(format!("spin cloud deploy printed no address:\n{out}")))
}

/// Whether the list at `items` that `path` answers names `name`.
fn listed(
    api: &Api,
    path: &str,
    query: &[(&str, &str)],
    items: &str,
    name: &str,
) -> Result<bool, Failure> {
    let listed = api.get(path, query)?.ok()?.json()?;
    let items = listed
        .pointer(items)
        .and_then(Value::as_array)
        .ok_or_else(|| Failure::new(format!("{API}{path} answered no list")))?;
    Ok(items
        .iter()
        .any(|item| item.pointer("/name").and_then(Value::as_str) == Some(name)))
}

fn answers(env: &Env) -> Result<(), Failure> {
    let token = env.secret(TOKEN)?;
    let component = env.var(COMPONENT).map_err(|_| {
        Failure::new(format!(
            "{COMPONENT} names no Spin component; set it to the release's herald-component-spin.wasm"
        ))
    })?;
    let name = hosts::name(&Stamp::new());
    let tree = Tree::of(env)?;
    let directory = tree.join("spin");
    std::fs::copy(component, tree.join(SOURCE))
        .map_err(|error| Failure::new(format!("{component} could not be copied: {error}")))?;
    let write = |file: &str, text: &str| {
        std::fs::write(directory.join(file), text)
            .map_err(|error| Failure::new(format!("spin/{file} could not be written: {error}")))
    };
    let shipped = std::fs::read_to_string(directory.join("spin.toml")).map_err(|error| {
        Failure::new(format!(
            "the tree's spin/spin.toml could not be read: {error}"
        ))
    })?;
    write("spin.toml", &manifest(&shipped, &name))?;
    write("herald.toml", &hosts::configured(STORE, None))?;
    let login = tempfile::tempdir()
        .map_err(|error| Failure::new(format!("no directory could be made: {error}")))?;
    let home = login.path().to_string_lossy().into_owned();
    let api = Api::new(API)?.bearer(token.expose())?;
    let spin = Program::named(env, "spin");
    let given = [
        Given::Secret(AUTH_TOKEN, &token),
        Given::Var(CONFIG_HOME, &home),
    ];
    let run = |args: &[&str], what: &str| {
        spin.run_in(&directory, &hosts::words(args), &given)
            .and_then(|ran| ran.succeeded(what))
    };
    let link = format!("sqlite:{DATABASE}={name}");
    let checked = run(
        &["cloud", "login", "--auth-method", "token"],
        "spin cloud login",
    )
    .and_then(|_| {
        run(
            &["cloud", "deploy", "--from", "spin.toml", "--link", &link],
            "spin cloud deploy",
        )
    })
    .and_then(|deployed| hosts::answers(&address(&deployed.out)?));
    cleaned(checked, || {
        let application = hosts::removed(
            &format!("the Fermyon Cloud app {name}"),
            run(
                &["cloud", "apps", "delete", &name],
                "spin cloud apps delete",
            )
            .map(drop),
            || {
                listed(
                    &api,
                    "/api/apps",
                    &[("searchText", name.as_str())],
                    "/items",
                    &name,
                )
            },
        );
        let database = hosts::removed(
            &format!("the SQLite database {name}"),
            run(
                &["cloud", "sqlite", "delete", &name, "--yes"],
                "spin cloud sqlite delete",
            )
            .map(drop),
            || listed(&api, "/api/sql-databases", &[], "/databases", &name),
        );
        match (application, database) {
            (Ok(()), outcome) | (outcome, Ok(())) => outcome,
            (Err(application), Err(database)) => {
                Err(Failure::new(format!("{application}\n{database}")))
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deploy_s_address_is_read_from_what_it_printed() {
        assert_eq!(
            address("Uploading herald...\nView application:   https://x.fermyon.app/\n"),
            Ok("https://x.fermyon.app/".to_owned())
        );
        assert_eq!(
            address("nothing"),
            Err(Failure::new(
                "spin cloud deploy printed no address:\nnothing"
            ))
        );
    }

    #[test]
    fn a_check_s_manifest_names_its_app_and_the_release_s_component() {
        let shipped = "spin_manifest_version = 2\n\n[application]\nname = \"herald\"\nversion = \"0.0.0\"\n\n[component.herald]\nsource = \"../../target/wasm32-wasip2/release/herald_wasi.wasm\"\nfiles = [{ source = \".\", destination = \"/\" }]\nsqlite_databases = [\"default\"]\n";
        assert_eq!(
            manifest(shipped, "herald-live-x"),
            "spin_manifest_version = 2\n\n[application]\nname = \"herald-live-x\"\nversion = \"0.0.0\"\n\n[component.herald]\nsource = \"../herald-component-spin.wasm\"\nfiles = [{ source = \".\", destination = \"/\" }]\nsqlite_databases = [\"default\"]\n"
        );
    }
}
