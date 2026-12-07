//! A value read from the host's environment, written `{ env = "NAME" }`:
//! the variable's value where it is set, a value still to fill where it is
//! not, and never a secret.

use herald_config::{Config, Files, Holder, Unread, Variable, Within, load, load_with};
use herald_core::{Prereleases, RouteId};
use herald_dest_discord::RouteOptions;

const HEAD: &str = r#"version = 1

[store]
kind = "sqlite"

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
channel = { env = "RELEASES_CHANNEL" }
prereleases = { env = "RELEASES_PRERELEASES" }
template = "herald:release"
"#;

/// A host giving no file and the variables it holds.
struct Host(&'static [(&'static str, &'static str)]);

impl Files for Host {
    fn read(&self, _: &str, _: Within<'_>) -> Result<String, Unread> {
        Err(Unread::Failed("no file".to_owned()))
    }

    fn read_inside(&self, _: &str) -> Result<String, String> {
        Err("no file".to_owned())
    }

    fn variable(&self, name: &str) -> Option<String> {
        self.0
            .iter()
            .find(|(held, _)| *held == name)
            .map(|(_, value)| (*value).to_owned())
    }
}

fn loaded(text: &str, host: &Host) -> Result<Config, String> {
    load_with("herald.toml", text, host, &crate::common::kinds())
        .map_err(|errors| errors.to_string())
}

fn read(key: &str, name: &str, set: bool) -> Variable {
    Variable {
        key: key.to_owned(),
        name: name.to_owned(),
        set,
    }
}

const SET: Host = Host(&[
    ("RELEASES_CHANNEL", "1566200000000000100"),
    ("RELEASES_PRERELEASES", "only"),
]);

#[test]
fn a_value_read_from_a_variable_set_is_the_variable_s_value() {
    let config = loaded(HEAD, &SET).unwrap();
    let route = &config.routes[0];
    assert_eq!(
        route
            .options
            .of::<RouteOptions>()
            .unwrap()
            .channel
            .as_deref(),
        Some("1566200000000000100")
    );
    assert_eq!(route.route.filter.prereleases, Prereleases::Only);
    assert_eq!(
        config.variables,
        [
            read("routes[0].channel", "RELEASES_CHANNEL", true),
            read("routes[0].prereleases", "RELEASES_PRERELEASES", true),
        ]
    );
    assert_eq!(config.unfilled.len(), 0);
    assert_eq!(
        config.read_from_env(),
        [
            "routes[0].channel is read from the variable RELEASES_CHANNEL.",
            "routes[0].prereleases is read from the variable RELEASES_PRERELEASES.",
        ]
    );
}

#[test]
fn a_variable_not_set_or_empty_is_a_value_still_to_fill() {
    for host in [
        Host(&[("RELEASES_PRERELEASES", "only")]),
        Host(&[("RELEASES_CHANNEL", ""), ("RELEASES_PRERELEASES", "only")]),
    ] {
        let config = loaded(HEAD, &host).unwrap();
        assert_eq!(
            config.variables[0],
            read("routes[0].channel", "RELEASES_CHANNEL", false)
        );
        assert_eq!(config.unfilled.len(), 1);
        let unfilled = &config.unfilled[0];
        assert_eq!(unfilled.variable.as_deref(), Some("RELEASES_CHANNEL"));
        assert_eq!(unfilled.holder, Holder::Route(RouteId::new("releases")));
        assert_eq!(
            unfilled.line(),
            "routes[0].channel is still to fill: it reads the variable RELEASES_CHANNEL, which is not set; the route releases runs once it is."
        );
        let (filled, left_out) = config.filled().unwrap();
        assert_eq!(filled.routes.len(), 0);
        assert_eq!(left_out.len(), 1);
    }
}

#[test]
fn a_value_still_to_fill_names_only_the_variable_written_at_it() {
    let text = format!(
        "{HEAD}\n[[routes]]\nid = \"drafts\"\nsources = [\"org\"]\ndestination = \"team\"\nchannel = \"<drafts channel id>\"\ntemplate = \"herald:release\"\n"
    );
    let config = loaded(&text, &Host(&[("RELEASES_PRERELEASES", "only")])).unwrap();
    let unfilled: Vec<(&str, Option<&str>)> = config
        .unfilled
        .iter()
        .map(|value| (value.key.as_str(), value.variable.as_deref()))
        .collect();
    assert_eq!(
        unfilled,
        [
            ("routes[0].channel", Some("RELEASES_CHANNEL")),
            ("routes[1].channel", None),
        ]
    );
}

#[test]
fn a_host_reading_files_through_one_function_sets_no_variable() {
    let config = load(
        "herald.toml",
        &HEAD.replace("prereleases = { env = \"RELEASES_PRERELEASES\" }\n", ""),
        &|_| Err("no file".to_owned()),
        &crate::common::kinds(),
    )
    .unwrap();
    assert_eq!(
        config.variables,
        [read("routes[0].channel", "RELEASES_CHANNEL", false)]
    );
    assert_eq!(config.unfilled.len(), 1);
}

#[test]
fn a_value_whose_variable_is_refused_is_told_once_where_its_stand_in_is_no_value() {
    let error = loaded(
        &HEAD.replace(
            "{ env = \"RELEASES_PRERELEASES\" }",
            "{ env = \"1PRERELEASES\" }",
        ),
        &SET,
    )
    .unwrap_err();
    assert!(
        error.contains("routes[0].prereleases.env: a value read from the host's environment is written { env = \"NAME\" }"),
        "{error}"
    );
    assert_eq!(error.matches("routes[0].prereleases").count(), 1, "{error}");
}

#[test]
fn a_mistake_in_a_value_read_says_the_variable_it_reads() {
    let error = loaded(
        HEAD,
        &Host(&[
            ("RELEASES_CHANNEL", "1566200000000000100"),
            ("RELEASES_PRERELEASES", "sometimes"),
        ]),
    )
    .unwrap_err();
    assert!(
        error.contains("it is read from the variable RELEASES_PRERELEASES"),
        "{error}"
    );
}

#[test]
fn a_secret_is_never_read_from_a_variable_nor_a_variable_named_as_one() {
    let error = loaded(
        &HEAD.replace(
            "token = { secret = \"HERALD_DISCORD_TOKEN\" }",
            "token = { env = \"DISCORD_TOKEN\" }",
        ),
        &SET,
    )
    .unwrap_err();
    assert!(
        error.contains("destinations.team.token: a secret is never read from a variable: write { secret = \"NAME\" }"),
        "{error}"
    );
    let error = loaded(
        &HEAD.replace("RELEASES_CHANNEL", "HERALD_DISCORD_TOKEN"),
        &SET,
    )
    .unwrap_err();
    assert!(
        error.contains("routes[0].channel.env: HERALD_DISCORD_TOKEN names a secret, at destinations.team.token; a secret is never read as a value"),
        "{error}"
    );
    assert_eq!(error.matches("routes[0].channel").count(), 1, "{error}");
}

#[test]
fn a_variable_is_named_by_letters_digits_and_underscores_and_told_once() {
    for written in ["{ env = \"1CHANNEL\" }", "{ env = 3 }", "{ env = \"\" }"] {
        let error = loaded(
            &HEAD.replace("{ env = \"RELEASES_CHANNEL\" }", written),
            &SET,
        )
        .unwrap_err();
        assert!(
            error.contains("routes[0].channel.env: a value read from the host's environment is written { env = \"NAME\" }"),
            "{written}: {error}"
        );
        assert_eq!(error.matches("routes[0].channel").count(), 1, "{error}");
    }
}

#[test]
fn a_kind_is_never_read_from_a_variable() {
    let error = loaded(
        &HEAD.replace("kind = \"discord\"", "kind = { env = \"KIND\" }"),
        &Host(&[("KIND", "discord")]),
    )
    .unwrap_err();
    assert!(error.contains("destinations.team.kind"), "{error}");
}
