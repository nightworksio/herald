//! `off = true` on a route, a board or a merge queue: loaded and checked as
//! though it were on, listed apart, and out of what runs.

use herald_config::{Config, load};
use herald_core::RouteId;

const HEAD: &str = r#"version = 1

[store]
kind = "sqlite"

[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"

[apps.ci]
projects = ["gate"]
routes = ["ci"]

[[routes]]
id = "news"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000100"
template = "herald:release"

[[routes]]
id = "ci"
sources = ["ci"]
kinds = ["message"]
destination = "discord"
channel = "1566200000000000100"
template = "herald:message"
"#;

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn loaded(text: &str) -> Result<Config, String> {
    load("herald.toml", text, &nothing, &crate::common::kinds()).map_err(|error| error.to_string())
}

#[test]
fn a_route_kept_off_is_checked_and_out_of_what_runs() {
    let off = HEAD.replace("id = \"ci\"\n", "id = \"ci\"\noff = true\n");
    let config = loaded(&off).unwrap();
    let ids: Vec<&str> = config
        .routes
        .iter()
        .map(|route| route.route.id.as_str())
        .collect();
    assert_eq!(ids, ["news"]);
    assert_eq!(config.off.routes, [RouteId::new("ci")]);
    assert!(config.off.boards.is_empty() && config.off.merge_queues.is_empty());
    assert_eq!(config.apps["ci"].routes.len(), 0);
    let on = loaded(HEAD).unwrap();
    assert_eq!(on.routes.len(), 2);
    assert_eq!(on.off, herald_config::Off::default());
    let broken = off.replace(
        "kinds = [\"message\"]\n",
        "kinds = [\"message\"]\nversions = \"*\"\n",
    );
    let error = loaded(&broken).unwrap_err();
    assert!(error.contains("routes[1].versions:"), "{error}");
}

#[test]
fn a_board_kept_off_runs_neither_its_report_nor_its_route() {
    let board = "\n[boards.queue]\nevery = \"1h\"\ndestination = \"discord\"\nchannel = \"1566200000000000100\"\n";
    let config = loaded(&format!("{HEAD}{board}off = true\n")).unwrap();
    assert!(!config.reports.contains_key("queue"));
    assert!(
        config
            .routes
            .iter()
            .all(|route| route.route.id.as_str() != "queue")
    );
    assert_eq!(config.off.boards, ["queue"]);
    assert_eq!(config.off.routes.len(), 0);
    let on = loaded(&format!("{HEAD}{board}")).unwrap();
    assert!(on.reports.contains_key("queue"));
    let unoff = loaded(&format!("{HEAD}{board}off = false\n")).unwrap();
    assert_eq!(unoff.off.boards.len(), 0);
}

#[test]
fn a_merge_queue_kept_off_is_checked_and_out_of_what_runs() {
    let queue = "\n[merge_queues.main]\nsource = \"gate\"\nbranch = \"main\"\n";
    let config = loaded(&format!("{HEAD}{queue}off = true\n")).unwrap();
    assert!(config.merge_queues.is_empty());
    assert_eq!(config.off.merge_queues, ["main"]);
    let on = loaded(&format!("{HEAD}{queue}")).unwrap();
    assert!(on.merge_queues.contains_key("main"));
    let blank = queue.replace("branch = \"main\"", "branch = \" \"");
    let error = loaded(&format!("{HEAD}{blank}off = true\n")).unwrap_err();
    assert!(error.contains("merge_queues.main.branch:"), "{error}");
}
