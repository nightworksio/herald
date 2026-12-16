//! A value still to fill, written `"<…>"`: the config is checked with a
//! value of its key's shape in its place, each is listed with what holds
//! it, and a run reads the config without what holds one.

use herald_config::{Config, Holder, StatusAccess, Unfilled, load};
use herald_core::{DestinationName, RouteId};
use herald_dest_discord::RouteOptions;

const HEAD: &str = r#"version = 1

[store]
kind = "sqlite"

[server]
url = "https://herald.example"

[status]
serve = true
access = "sign-in"

[status.sign_in]
source = "gate"
client_id = "<the herald App's client id>"

[github_apps.herald]
client_id = "<the herald App's client id>"
private_key = { secret = "HERALD_APP_KEY" }

[destinations.agency]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[destinations.agency.interactions]
application = "<Discord application id>"
guild = "<agency Discord server id>"
key = "<Discord application public key, hex>"

[destinations.mail]
kind = "email"
transport = "gmail"
service_account = "<service account address>"
private_key = { secret = "HERALD_GMAIL_KEY" }
user = "website@example.org"
from = "Releases <website@example.org>"

[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"
app = "herald"

[apps.ci]
projects = ["gate"]
routes = ["ci"]

[people.owner]
chat = { agency = "<owner's Discord user id>" }

[[routes]]
id = "news"
sources = ["gate"]
destination = "agency"
channel = "<agency channel id>"
template = "herald:release"

[[routes]]
id = "ci"
sources = ["ci"]
kinds = ["message"]
destination = "agency"
channel = "<agency channel id>"
template = "herald:message"

[[routes]]
id = "mailed"
sources = ["gate"]
destination = "mail"
to = ["<first owner's address>", "<second owner's address>"]
template = "herald:release"
"#;

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn loaded(text: &str) -> Result<Config, String> {
    load("herald.toml", text, &nothing, &crate::common::kinds()).map_err(|error| error.to_string())
}

fn unfilled(key: &str, placeholder: &str, holder: Holder) -> Unfilled {
    Unfilled {
        key: key.to_owned(),
        placeholder: placeholder.to_owned(),
        variable: None,
        holder,
        stand_in: None,
    }
}

/// What `unfilled` says of the value at `key`, stood in for as `stand_in`.
fn stood(key: &str, placeholder: &str, holder: Holder, stand_in: &str) -> Unfilled {
    Unfilled {
        stand_in: Some(stand_in.to_owned()),
        ..unfilled(key, placeholder, holder)
    }
}

fn channel(config: &Config, id: &str) -> String {
    let route = config
        .routes
        .iter()
        .find(|route| route.route.id.as_str() == id)
        .unwrap();
    route
        .options
        .of::<RouteOptions>()
        .unwrap()
        .channel
        .clone()
        .unwrap()
}

#[test]
fn a_config_holding_placeholders_loads_and_lists_each_with_what_holds_it() {
    let config = loaded(HEAD).unwrap();
    let agency = || Holder::Destination(DestinationName::new("agency"));
    let route = |id: &str| Holder::Route(RouteId::new(id));
    let snowflake = |n: u8| format!("0000000000000000{n}");
    assert_eq!(
        config.unfilled,
        [
            stood(
                "status.sign_in.client_id",
                "<the herald App's client id>",
                Holder::Config,
                "unset-1"
            ),
            stood(
                "github_apps.herald.client_id",
                "<the herald App's client id>",
                Holder::Config,
                "unset-1"
            ),
            stood(
                "destinations.agency.interactions.application",
                "<Discord application id>",
                agency(),
                &snowflake(2)
            ),
            stood(
                "destinations.agency.interactions.guild",
                "<agency Discord server id>",
                agency(),
                &snowflake(3)
            ),
            stood(
                "destinations.agency.interactions.key",
                "<Discord application public key, hex>",
                agency(),
                &format!("{}4", "0".repeat(63))
            ),
            stood(
                "destinations.mail.service_account",
                "<service account address>",
                Holder::Destination(DestinationName::new("mail")),
                "unset-5@unset-5.invalid"
            ),
            stood(
                "people.owner.chat.agency",
                "<owner's Discord user id>",
                Holder::Config,
                "unset-6"
            ),
            stood(
                "routes[0].channel",
                "<agency channel id>",
                route("news"),
                &snowflake(7)
            ),
            stood(
                "routes[1].channel",
                "<agency channel id>",
                route("ci"),
                &snowflake(7)
            ),
            stood(
                "routes[2].to[0]",
                "<first owner's address>",
                route("mailed"),
                "unset-8@unset-8.invalid"
            ),
            stood(
                "routes[2].to[1]",
                "<second owner's address>",
                route("mailed"),
                "unset-9@unset-9.invalid"
            ),
        ]
    );
    assert_eq!(
        config.unstood("the App unset-1 posts to 00000000000000007."),
        "the App status.sign_in.client_id and github_apps.herald.client_id, still to fill posts to routes[0].channel and routes[1].channel, still to fill."
    );
    assert_eq!(channel(&config, "news"), channel(&config, "ci"));
    assert!(!channel(&config, "news").contains('<'));
    let StatusAccess::SignIn(sign_in) = &config.status.access else {
        panic!("{:?}", config.status.access);
    };
    assert_eq!(sign_in.client_id, config.github_apps["herald"].issuer);
    assert_ne!(
        config.people.0["owner"].chat[&DestinationName::new("agency")],
        sign_in.client_id
    );
}

#[test]
fn a_value_only_written_in_angle_brackets_or_in_a_template_is_no_placeholder() {
    let written = HEAD.replace(
        "template = \"herald:release\"\n\n[[routes]]\nid = \"ci\"",
        "template = \"release\"\n\n[[routes]]\nid = \"ci\"",
    ) + "\n[templates.release]\ntitle = \"<b>\"\nbody = \"{{ event.title }}\"\n";
    let config = loaded(&written).unwrap();
    assert_eq!(config.unfilled.len(), loaded(HEAD).unwrap().unfilled.len());
    assert!(
        config
            .unfilled
            .iter()
            .all(|value| !value.key.starts_with("templates"))
    );
}

#[test]
fn a_placeholder_at_a_key_no_platform_issues_is_checked_as_it_is_written() {
    let error = loaded(&HEAD.replace(
        "repository = \"nightworksio/php-mutation-gate\"",
        "repository = \"<the repository>\"",
    ))
    .unwrap_err();
    assert!(error.contains("sources.gate"), "{error}");
}

#[test]
fn a_run_reads_the_config_without_each_route_and_destination_holding_one() {
    let filled = |text: &str| loaded(text).unwrap().filled();
    let whole = filled(HEAD).unwrap_err();
    assert_eq!(
        whole.parts().first().map(String::as_str),
        Some(
            "status.sign_in.client_id is still to fill: \"<the herald App's client id>\"; herald runs once it is."
        ),
        "{whole}"
    );
    assert!(whole.parts().len() > 1, "{whole}");
    let routed = HEAD
        .replace("\"<the herald App's client id>\"", "\"Iv23liHerald\"")
        .replace("\"<owner's Discord user id>\"", "\"423456789012345678\"");
    let (config, lines) = filled(&routed).unwrap();
    assert_eq!(config.routes.len(), 0);
    assert!(config.destinations.is_empty());
    assert_eq!(config.apps["ci"].routes.len(), 0);
    assert_eq!(config.unfilled.len(), 0);
    assert_eq!(lines.len(), 8);
    assert_eq!(
        lines[0],
        "destinations.agency.interactions.application is still to fill: \"<Discord application id>\"; the destination agency and each route to it run once it is."
    );
    let mailed = routed
        .replace(
            "\"<first owner's address>\", \"<second owner's address>\"",
            "\"a@example.org\"",
        )
        .replace(
            "\"<service account address>\"",
            "\"herald@example.iam.gserviceaccount.com\"",
        );
    let (config, lines) = filled(&mailed).unwrap();
    let ids: Vec<&str> = config
        .routes
        .iter()
        .map(|route| route.route.id.as_str())
        .collect();
    assert_eq!(ids, ["mailed"]);
    assert_eq!(config.destinations.len(), 1);
    assert_eq!(lines.len(), 5);
}

fn boarded(tables: &str) -> Config {
    let filled = HEAD
        .replace("\"<the herald App's client id>\"", "\"Iv23liHerald\"")
        .replace("\"<owner's Discord user id>\"", "\"423456789012345678\"")
        .replace("\"<Discord application id>\"", "\"123456789012345678\"")
        .replace("\"<agency Discord server id>\"", "\"323456789012345678\"")
        .replace(
            "\"<Discord application public key, hex>\"",
            &format!("\"{}\"", "a".repeat(64)),
        );
    let board = "\n[boards.queue]\nevery = \"1h\"\ndestination = \"agency\"\nchannel = \"<queue channel id>\"\n";
    loaded(&format!("{filled}{tables}{board}")).unwrap()
}

#[test]
fn a_board_holding_one_is_out_of_a_run_with_its_report() {
    let config = boarded("");
    assert!(config.reports.contains_key("queue"));
    assert!(config.unfilled.contains(&stood(
        "boards.queue.channel",
        "<queue channel id>",
        Holder::Board("queue".to_owned()),
        "00000000000000005"
    )));
    let (run, _) = config.filled().unwrap();
    assert!(!run.reports.contains_key("queue"));
    assert!(
        run.routes
            .iter()
            .all(|route| route.route.id.as_str() != "queue")
    );
}

#[test]
fn a_board_holding_one_leaves_its_report_in_a_run_a_route_still_in_it_takes() {
    let (run, _) = boarded(
        "\n[[routes]]\nid = \"watching\"\nsources = [\"queue\"]\ndestination = \"agency\"\nchannel = \"523456789012345678\"\ntemplate = \"herald:queue\"\n",
    )
    .filled()
    .unwrap();
    let ids: Vec<&str> = run
        .routes
        .iter()
        .map(|route| route.route.id.as_str())
        .collect();
    assert_eq!(ids, ["watching"]);
    assert!(run.reports.contains_key("queue"));
}
