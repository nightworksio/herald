//! What a config needs at each platform (ADR-0100): each permission its
//! destinations, sources and store use, the routes that need it, and each
//! host they call.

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
use = "herald:announce-releases"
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
    let read = tables("herald.toml", CONFIG, &nothing).unwrap();
    let ids: Vec<&str> = read
        .routes
        .iter()
        .filter_map(|route| route.get("id").and_then(toml::Value::as_str))
        .collect();
    assert_eq!(ids, ["news", "quiet", "releases-releases"]);
    assert_eq!(read.destinations.len(), 4);
    assert_eq!(read.sources.len(), 1);
    assert!(read.views.is_empty() && read.reports.is_empty());
    assert!(read.rules.is_empty() && read.merge_queues.is_empty());
    assert!(tables("herald.toml", "version = [", &nothing).is_err());
    assert_eq!(
        tables("herald.toml", "version = 1\n", &nothing).unwrap(),
        herald_config::Tables::default()
    );
}

#[test]
fn each_destination_needs_what_its_table_and_its_routes_ask_for_and_calls_its_hosts() {
    let read = tables("herald.toml", CONFIG, &nothing).unwrap();
    let found = needs(&read, &crate::common::kinds());
    let chat = found.iter().find(|needs| needs.name == "chat").unwrap();
    assert_eq!((chat.role, chat.kind), (Role::Destination, "slack"));
    let said: Vec<(Vec<&str>, Vec<String>)> = chat
        .needs
        .iter()
        .map(|need| {
            (
                need.permit.platform_permission.to_vec(),
                need.by.iter().map(ToString::to_string).collect(),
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
            (vec!["pins:write"], vec!["route `news`".to_owned()]),
            (vec!["pins:read"], vec!["route `news`".to_owned()]),
        ]
    );
    assert_eq!(chat.hosts, ["https://slack.com/api"]);
    let gov = found.iter().find(|needs| needs.name == "gov").unwrap();
    assert_eq!(gov.needs.len(), 1);
    assert_eq!(gov.needs[0].permit.platform_permission, &[] as &[&str]);
    assert_eq!(gov.hosts, ["https://hooks.slack-gov.com"]);
    assert!(found.iter().all(|needs| !needs.name.starts_with("unk")));
    let app = found.iter().find(|needs| needs.name == "app").unwrap();
    assert_eq!((app.role, app.kind), (Role::Source, "github"));
}

const FORGE: &str = r#"version = 1
[sources.app]
kind = "github"
repository = "nightworksio/app"
token = { secret = "READ" }

[sources.lab]
kind = "gitlab"
repository = "nightworksio/lab"
signals = ["release"]

[sources.lab.repositories.sub]
signals = ["run"]

[sources.org]
kind = "github"
owner = "nightworksio"
token = { secret = "READ" }

[sources.quiet]
kind = "forgejo"
repository = "nightworksio/quiet"

[views.board]
sources = ["app", "org"]
overviews = ["capacity", "advisories"]
conflicts = true
release = { milestone = "v2.*", blocked_by = ["label"] }

[views.unwatched]
sources = ["quiet"]

[reports.daily]
view = "board"

[rules.flaky]
view = "board"
flaky = { rerun = true }

[merge_queues.main]
source = "app"
branch = "main"
write = { app = "herald" }
"#;

fn features(
    needs: &[herald_config::Needs],
    name: &str,
) -> Vec<(String, Vec<String>, Vec<&'static str>)> {
    needs
        .iter()
        .filter(|needs| needs.name == name)
        .flat_map(|needs| &needs.needs)
        .map(|need| {
            (
                need.permit.feature.to_owned(),
                need.by.iter().map(ToString::to_string).collect(),
                need.depends.clone(),
            )
        })
        .collect()
}

fn needed<'a>(
    said: &'a [(String, Vec<String>, Vec<&'static str>)],
    feature: &str,
) -> Option<&'a (String, Vec<String>, Vec<&'static str>)> {
    said.iter().find(|(named, _, _)| named.starts_with(feature))
}

#[test]
fn a_source_needs_what_each_watched_view_rule_and_merge_queue_naming_it_asks_for() {
    let read = tables("herald.toml", FORGE, &nothing).unwrap();
    assert_eq!(read.views.len(), 2);
    assert_eq!(
        (
            read.reports.len(),
            read.rules.len(),
            read.merge_queues.len()
        ),
        (1, 1, 1)
    );
    let found = needs(&read, &crate::common::kinds());
    let app = features(&found, "app");
    let by = |feature: &str| needed(&app, feature).map(|(_, by, _)| by.clone());
    assert_eq!(by("read the repository, each member's"), Some(vec![]));
    assert_eq!(by("read its releases"), Some(vec![]));
    assert_eq!(by("read its workflow runs"), None);
    assert_eq!(
        by("read the workflow runs a view's capacity overview counts"),
        Some(vec!["view `board`".to_owned()])
    );
    assert_eq!(
        by("read its code scanning alerts"),
        Some(vec!["view `board`".to_owned()])
    );
    assert_eq!(
        by("read the files a view's pull requests change"),
        Some(vec!["view `board`".to_owned()])
    );
    assert_eq!(
        by("read the check runs on a pull request's head"),
        Some(vec![
            "view `board`".to_owned(),
            "merge queue `main`".to_owned()
        ])
    );
    assert_eq!(
        by("read the failed runs and their jobs a rule plans"),
        Some(vec!["rule `flaky`".to_owned()])
    );
    assert_eq!(
        by("read its milestones, and a view release's milestone header"),
        Some(vec!["view `board`".to_owned()])
    );
    assert_eq!(
        by("hand a pull request to GitHub's merge queue"),
        Some(vec!["merge queue `main`".to_owned()])
    );
    assert_eq!(by("merge a pull request, for herald's own queue"), None);
    assert_eq!(
        by("revoke a minted App token"),
        Some(vec!["merge queue `main`".to_owned()])
    );
    assert_eq!(
        by("find a GitHub App's installation"),
        Some(vec!["merge queue `main`".to_owned()])
    );
    assert_eq!(by("read an organization's code scanning"), None);
    let org = features(&found, "org");
    let organization = needed(&org, "read an organization's code scanning").unwrap();
    assert_eq!(organization.1, ["view `board`"]);
    assert_eq!(organization.2, ["the owner being an organization"]);
    assert_eq!(
        needed(&org, "search the owner's open pull requests")
            .unwrap()
            .1,
        ["view `board`"]
    );
    assert_eq!(
        needed(&org, "list the owner's repositories").unwrap().1,
        Vec::<String>::new()
    );
    let lab = features(&found, "lab");
    assert_eq!(
        needed(&lab, "read its pipelines").unwrap().1,
        Vec::<String>::new()
    );
    assert!(needed(&lab, "read its releases").is_some());
    assert!(needed(&lab, "list its tags").is_none());
    let quiet = features(&found, "quiet");
    assert!(needed(&quiet, "list its pull requests").is_none());
}

#[test]
fn the_built_in_queue_view_names_every_source_a_report_watches_it_for() {
    let config = format!("{FORGE}\n[reports.queue]\n");
    let read = tables("herald.toml", &config, &nothing).unwrap();
    let found = needs(&read, &crate::common::kinds());
    let quiet = features(&found, "quiet");
    assert_eq!(
        needed(&quiet, "list its pull requests").unwrap().1,
        ["view `queue`"]
    );
    let replaced = format!("{config}\n[views.queue]\nsources = [\"app\"]\n");
    let read = tables("herald.toml", &replaced, &nothing).unwrap();
    let found = needs(&read, &crate::common::kinds());
    assert!(needed(&features(&found, "quiet"), "list its pull requests").is_none());
}

#[test]
fn a_config_s_tables_hold_the_views_rules_and_merge_queues_its_presets_adopt() {
    let config = r#"version = 1
[destinations.chat]
kind = "slack"
token = { secret = "BOT" }

[sources.app]
kind = "github"
repository = "nightworksio/app"

[presets.reviews]
use = "herald:review-reminders"
destination = "chat"
channel = "C0123456789"
sources = ["app"]

[presets.queue]
use = "herald:merge-queue-small-team"
source = "app"
branch = "main"
write = { token = { secret = "HERALD_MERGE_TOKEN" } }
"#;
    let read = tables("herald.toml", config, &nothing).unwrap();
    let keys = |table: &toml::Table| table.keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&read.views), ["reviews-reviews"]);
    assert_eq!(keys(&read.rules), ["reviews-reviews"]);
    assert_eq!(keys(&read.merge_queues), ["queue-queue"]);
    assert_eq!(
        read.merge_queues["queue-queue"]["runs"].as_str(),
        Some("herald")
    );
}

#[test]
fn a_destination_or_source_that_is_not_a_table_needs_nothing() {
    let read = tables(
        "herald.toml",
        "version = 1\ndestinations.chat = 1\nsources.app = \"github\"\n",
        &nothing,
    )
    .unwrap();
    assert_eq!(needs(&read, &crate::common::kinds()), Vec::new());
}

#[test]
fn a_destination_no_route_names_calls_the_hosts_its_own_table_asks_for() {
    let read = tables(
        "herald.toml",
        "version = 1\n[destinations.chat]\nkind = \"slack\"\ntoken = { secret = \"BOT\" }\n",
        &nothing,
    )
    .unwrap();
    let found = needs(&read, &crate::common::kinds());
    let [chat] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(chat.hosts, ["https://slack.com/api"]);
}

const BOARDS: &str = r#"version = 1
[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[sources.app]
kind = "github"
repository = "nightworksio/app"

[boards.pinned]
destination = "discord"
channel = "1566200000000000100"
pin = true

[boards.living]
destination = "discord"
channel = "1566200000000000101"

[boards.unpinned]
destination = "discord"
channel = "1566200000000000102"
pin = false

[destinations.chat]
kind = "slack"
token = { secret = "BOT" }

[boards.slacked]
destination = "chat"
channel = "C0123456789"

[[routes]]
id = "news"
destination = "discord"
sources = ["app"]
channel = "1566200000000000103"
"#;

#[test]
fn a_board_pins_as_its_living_route_does_and_needs_what_pinning_needs() {
    let read = tables("herald.toml", BOARDS, &nothing).unwrap();
    let ids: Vec<&str> = read
        .routes
        .iter()
        .filter_map(|route| route.get("id").and_then(toml::Value::as_str))
        .collect();
    assert_eq!(ids, ["news", "living", "pinned", "slacked", "unpinned"]);
    let found = needs(&read, &crate::common::kinds());
    let said = features(&found, "discord");
    let (_, by, _) = needed(&said, "pin each announcement").unwrap();
    assert_eq!(by, &["route `living`", "route `pinned`"]);
    let slack = features(&found, "chat");
    let (_, by, _) = needed(&slack, "pin a route's post").unwrap();
    assert_eq!(by, &["route `slacked`"]);
}

#[test]
fn the_store_needs_what_its_kind_declares_and_calls_the_api_its_table_names() {
    let read = tables(
        "herald.toml",
        "version = 1\n[store]\nkind = \"repo-variables\"\ntoken = { secret = \"VARS\" }\nkey = { secret = \"KEY\" }\napi = \"https://ghe.example/api/v3\"\n",
        &nothing,
    )
    .unwrap();
    let found = needs(&read, &crate::common::kinds());
    let [store] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(
        (store.role, store.name.as_str(), store.kind),
        (Role::Store, "store", "repo-variables")
    );
    let permissions: Vec<&[&str]> = store
        .needs
        .iter()
        .map(|need| need.permit.platform_permission)
        .collect();
    assert_eq!(
        permissions,
        [&["Variables: write", "a classic token's `repo`"][..]]
    );
    assert_eq!(store.hosts, ["https://ghe.example/api/v3"]);
    let mut credentials = store.credentials.clone();
    credentials.sort();
    assert_eq!(credentials, ["key", "token"]);
}

#[test]
fn a_store_of_no_kind_herald_declares_needs_nothing() {
    for store in [
        "",
        "[store]\nkind = \"carrier-pigeon\"\n",
        "[store]\npath = \"x\"\n",
    ] {
        let read = tables("herald.toml", &format!("version = 1\n{store}"), &nothing).unwrap();
        assert_eq!(needs(&read, &crate::common::kinds()), Vec::new(), "{store}");
    }
}

#[test]
fn a_feed_calls_the_url_it_writes_or_the_one_its_secret_holds() {
    let called = |url: &str| {
        let text = format!("version = 1\n[sources.blog]\nkind = \"feed\"\nurl = {url}\n");
        let read = tables("herald.toml", &text, &nothing).unwrap();
        let found = needs(&read, &crate::common::kinds());
        let [blog] = found.as_slice() else {
            panic!("{found:?}");
        };
        (blog.hosts.clone(), blog.credentials.clone())
    };
    assert_eq!(
        called("\"https://blog.example/feed.xml\""),
        (vec!["https://blog.example/feed.xml".to_owned()], Vec::new())
    );
    assert_eq!(
        called("{ secret = \"PRIVATE_FEED\" }"),
        (
            vec!["the URL the secret PRIVATE_FEED holds".to_owned()],
            vec!["url".to_owned()]
        )
    );
}
