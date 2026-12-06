//! `[layers.<host>.store]`: a host's own store, the config read once more
//! with it in `[store]`'s place, and the config each host reads.

use herald_config::{Config, load};

const HEAD: &str = r#"version = 1

[store]
kind = "repo-variables"
repository = "lemonfiber/lemonfiber"
token = { secret = "HERALD_STORE_TOKEN" }
key = { secret = "HERALD_STORE_KEY" }

[destinations.team]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[sources.org]
kind = "github"
owner = "lemonfiber"

[[routes]]
id = "releases"
sources = ["org"]
destination = "team"
channel = "1566200000000000100"
template = "herald:release"
"#;

const WORKER: &str =
    "\n[layers.worker.store]\nkind = \"d1\"\nkey = { secret = \"HERALD_STORE_KEY\" }\n";

fn loaded(text: &str) -> Result<Config, String> {
    load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .map_err(|errors| errors.to_string())
}

#[test]
fn a_host_naming_a_store_of_its_own_reads_the_config_with_it() {
    let config = loaded(&format!("{HEAD}{WORKER}")).unwrap();
    assert_eq!(config.store.kind(), "repo-variables");
    assert_eq!(config.store_key(), "store");
    assert_eq!(config.layers.on, None);
    assert_eq!(
        config
            .layers
            .each
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["worker"]
    );
    let actions = config.clone().on("actions");
    assert_eq!(actions.store.kind(), "repo-variables");
    assert_eq!(actions.layers.each.len(), 1);
    let worker = config.on("worker");
    assert_eq!(worker.store.kind(), "d1");
    assert_eq!(worker.store_key(), "layers.worker.store");
    assert_eq!(worker.layers.on.as_deref(), Some("worker"));
    assert!(worker.layers.each.is_empty());
    assert_eq!(worker.routes.len(), 1);
    let d1 = loaded(&HEAD.replace(
        "kind = \"repo-variables\"\nrepository = \"lemonfiber/lemonfiber\"\ntoken = { secret = \"HERALD_STORE_TOKEN\" }\n",
        "kind = \"d1\"\n",
    ))
    .unwrap();
    assert_eq!(worker.store, d1.store);
}

#[test]
fn a_layer_names_a_host_herald_runs_on_and_its_store_alone() {
    let error = loaded(&format!(
        "{HEAD}\n[layers.moon.store]\nkind = \"d1\"\n\n[layers.deno]\nstore = {{ kind = \"deno-kv\" }}\nretry = 3\n\n[layers.spin]\n"
    ))
    .unwrap_err();
    for wanted in [
        "layers.moon: no host is named \"moon\"; the hosts are \"actions\", \"worker\"",
        "layers.deno.retry: a layer sets its own store alone; remove it",
        "layers.spin: give the host its store, [layers.spin.store] with kind = one of ",
    ] {
        assert!(error.contains(wanted), "{wanted}\n{error}");
    }
}

#[test]
fn a_layer_is_a_table() {
    let error = loaded(&format!("{HEAD}\n[layers]\nworker = \"d1\"\n")).unwrap_err();
    assert!(
        error.contains("layers.worker: layers.worker is a table; write [layers.worker]"),
        "{error}"
    );
}

#[test]
fn a_layer_s_store_is_checked_at_its_own_key_and_against_every_route() {
    let error = loaded(&format!(
        "{HEAD}\n[layers.worker.store]\nkind = \"d1\"\nretention = 3\n"
    ))
    .unwrap_err();
    assert!(error.contains("layers.worker.store"), "{error}");
    let quiet = HEAD.replace(
        "template = \"herald:release\"\n",
        "template = \"herald:release\"\nquiet = { between = [\"19:00\", \"08:00\"] }\n",
    );
    assert!(loaded(&quiet).is_ok());
    let error = loaded(&format!(
        "{quiet}\n[layers.server.store]\nkind = \"markers\"\n"
    ))
    .unwrap_err();
    assert!(
        error.contains("routes[0].quiet: the markers store keeps no records"),
        "{error}"
    );
    assert_eq!(error.matches("routes[0].quiet").count(), 1, "{error}");
}

#[test]
fn a_mistake_outside_the_layers_is_told_once() {
    let error = loaded(&format!("{HEAD}{WORKER}").replace(
        "channel = \"1566200000000000100\"\n",
        "channel = \"1566200000000000100\"\ncolour = \"red\"\n",
    ))
    .unwrap_err();
    let told = error.lines().filter(|line| line.contains("colour"));
    assert_eq!(told.count(), 1, "{error}");
}
