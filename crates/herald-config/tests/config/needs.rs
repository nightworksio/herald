//! What a config needs at each platform (ADR-0100): each permission its
//! destinations and sources use, the routes that need it, and each host
//! they call.

use herald_config::{Role, needs, tables};

const CONFIG: &str = r#"version = 1
[destinations.chat]
kind = "slack"
token = { secret = "BOT" }

[destinations.gov]
kind = "slack"
webhook = { secret = "HOOK" }
domain = "slack-gov.com"

[destinations.unknown]
kind = "carrier-pigeon"

[destinations.unkinded]
token = { secret = "BOT" }

[sources.app]
kind = "github"
repository = "nightworksio/app"

[presets.releases]
use = "releases"
destination = "gov"
sources = ["app"]

[[routes]]
id = "news"
destination = "chat"
sources = ["app"]
channel = "C0123456789"
pin = "markers"

[[routes]]
id = "quiet"
destination = "chat"
sources = ["app"]
channel = "C0123456789"
"#;

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

#[test]
fn a_config_s_tables_hold_its_routes_and_the_routes_its_presets_adopt() {
    let tables = tables("herald.toml", CONFIG, &nothing).unwrap();
    let ids: Vec<&str> = tables
        .routes
        .iter()
        .filter_map(|route| route.get("id").and_then(toml::Value::as_str))
        .collect();
    assert_eq!(ids, ["news", "quiet", "releases-releases"]);
    assert_eq!(tables.destinations.len(), 4);
    assert_eq!(tables.sources.len(), 1);
    assert!(tables("herald.toml", "version = [", &nothing).is_err());
    assert_eq!(
        tables("herald.toml", "version = 1\n", &nothing).unwrap(),
        herald_config::Tables::default()
    );
}

#[test]
fn each_destination_needs_what_its_table_and_its_routes_ask_for_and_calls_its_hosts() {
    let tables = tables("herald.toml", CONFIG, &nothing).unwrap();
    let needs = needs(&tables, &crate::common::kinds());
    let chat = needs.iter().find(|needs| needs.name == "chat").unwrap();
    assert_eq!((chat.role, chat.kind), (Role::Destination, "slack"));
    let said: Vec<(Vec<&str>, Vec<&str>)> = chat
        .needs
        .iter()
        .map(|need| {
            (
                need.permit.platform_permission.to_vec(),
                need.routes.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (vec!["chat:write"], vec![]),
            (vec![], vec![]),
            (vec!["users:read"], vec![]),
            (vec!["channels:history", "groups:history"], vec![]),
            (vec!["pins:write"], vec!["news"]),
            (vec!["pins:read"], vec!["news"]),
        ]
    );
    assert_eq!(chat.hosts, ["https://slack.com/api"]);
    let gov = needs.iter().find(|needs| needs.name == "gov").unwrap();
    assert_eq!(gov.needs.len(), 1);
    assert_eq!(gov.needs[0].permit.platform_permission, &[] as &[&str]);
    assert_eq!(gov.hosts, ["https://hooks.slack-gov.com"]);
    assert!(needs.iter().all(|needs| !needs.name.starts_with("unk")));
    let app = needs.iter().find(|needs| needs.name == "app").unwrap();
    assert_eq!((app.role, app.kind), (Role::Source, "github"));
}
