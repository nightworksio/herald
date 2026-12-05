//! The templates herald ships, one for each kind it announces, named
//! `herald:<kind>` (ADR-0095): each renders every sample of its kind
//! within every destination's limits, and a config's own table of its
//! name replaces it.

use std::fmt::Write as _;

use herald_config::{ANNOUNCING, Config, KIND_TEMPLATES, announcing, kind_template, load, samples};
use herald_core::{Context, Kind, RouteId, TemplateName, body_template, title_template};

const DESTINATIONS: &str = r#"version = 1

[store]
kind = "sqlite"

[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[destinations.mastodon]
kind = "mastodon"
server = "https://mastodon.example"
token = { secret = "HERALD_MASTODON_TOKEN" }

[destinations.matrix]
kind = "matrix"
homeserver = "https://matrix.example"
token = { secret = "HERALD_MATRIX_TOKEN" }

[destinations.slack]
kind = "slack"
webhook = { secret = "HERALD_SLACK_WEBHOOK" }

[destinations.teams]
kind = "teams"
webhook = { secret = "HERALD_TEAMS_WEBHOOK" }

[destinations.actor]
kind = "activitypub"
domain = "herald.example"
key = { secret = "HERALD_ACTIVITYPUB_KEY" }
"#;

/// Each destination of [`DESTINATIONS`] that renders a template, with the keys
/// a route to it gives.
const PLACES: &[(&str, &str)] = &[
    ("discord", "channel = \"1566200000000000100\"\n"),
    ("mastodon", ""),
    ("matrix", "room = \"!room:matrix.example\"\n"),
    ("slack", ""),
    ("teams", ""),
    ("actor", "actor = \"herald\"\n"),
];

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn loaded(text: &str) -> Config {
    load("herald.toml", text, &nothing, &crate::common::kinds()).unwrap()
}

/// [`DESTINATIONS`] and [`ANNOUNCING`] with a route of each kind's shipped template to each
/// destination, with `tables` after them.
fn routed(tables: &str) -> String {
    let mut text = format!("{DESTINATIONS}\n{ANNOUNCING}");
    for template in KIND_TEMPLATES {
        for (destination, place) in PLACES {
            let private = if template.kind == &Kind::ALERT {
                "private = false\n"
            } else {
                ""
            };
            let _ = write!(
                text,
                "\n[[routes]]\nid = \"{kind}-{destination}\"\nsources = [\"{source}\"]\nkinds = [\"{kind}\"]\ndestination = \"{destination}\"\ntemplate = \"{name}\"\n{private}{place}",
                kind = template.kind,
                source = announcing(template.kind),
                name = template.name().as_str(),
            );
        }
    }
    text.push_str(tables);
    text
}

/// The title and body `config`'s template `name` renders for the plain
/// sample of `kind`.
fn rendered(config: &Config, name: &TemplateName, kind: &Kind) -> (String, String) {
    let event = &samples(config.kinds.get(kind).unwrap())[0];
    let context = Context {
        event,
        route: &RouteId::new("sample"),
        herald: herald_core::itself::VERSION,
        group: None,
        view: None,
    };
    (
        config
            .templates
            .render_line(&title_template(name), &context)
            .unwrap(),
        config
            .templates
            .render(&body_template(name), &context)
            .unwrap(),
    )
}

#[test]
fn each_kind_s_template_renders_every_sample_of_its_kind_on_every_destination() {
    let config = loaded(&routed(""));
    assert_eq!(config.routes.len(), KIND_TEMPLATES.len() * PLACES.len());
    for route in &config.routes {
        let kind = route.route.id.as_str().rsplit_once('-').unwrap().0;
        assert_eq!(
            route
                .route
                .rendering
                .as_ref()
                .and_then(herald_core::Rendering::template)
                .map(TemplateName::as_str),
            Some(format!("herald:{kind}").as_str())
        );
    }
    let shown: Vec<(String, String)> = [
        Kind::RELEASE,
        Kind::PACKAGE_VERSION,
        Kind::FEED_ENTRY,
        Kind::ALERT,
        Kind::PULL_REQUEST,
        Kind::ISSUE,
    ]
    .iter()
    .map(|kind| rendered(&config, &kind_template(kind).unwrap().name(), kind))
    .collect();
    let body = "## Added\n\n- a sample change";
    assert_eq!(
        shown,
        [
            ("sample-project v1.2.0".to_owned(), body.to_owned()),
            (
                "sample-project sample package v1.2.0".to_owned(),
                body.to_owned()
            ),
            (
                "sample-project: A sample entry".to_owned(),
                "The sample entry's text.".to_owned()
            ),
            (
                "sample-project: Code scanning alert #1 opened: A sample finding".to_owned(),
                "Severity: high.".to_owned()
            ),
            (
                "sample-project: Pull request #1 merged: Add a sample".to_owned(),
                "- by sample\\-author\n- add\\-a\\-sample into main\n- labels: enhancement\n"
                    .to_owned()
            ),
            (
                "sample-project: Issue #3 closed: A sample issue".to_owned(),
                "- by sample\\-author\n- labels: bug\n".to_owned()
            ),
        ]
    );
}

#[test]
fn each_kind_herald_ships_has_one_template_named_for_it_and_a_config_s_own_table_replaces_it() {
    let shipped: Vec<&Kind> = KIND_TEMPLATES
        .iter()
        .map(|template| template.kind)
        .collect();
    let specs = herald_core::KindSpecs::default();
    let kinds: Vec<&Kind> = specs.iter().map(|spec| &spec.kind).collect();
    assert_eq!(shipped, kinds);
    for template in KIND_TEMPLATES {
        assert_eq!(
            kind_template(template.kind).map(herald_config::KindTemplate::name),
            Some(TemplateName::new(format!("herald:{}", template.kind)))
        );
    }
    assert!(kind_template(&Kind::new("deploy").unwrap()).is_none());
    let config = loaded(&routed(
        "\n[templates.\"herald:release\"]\ntitle = \"{{ event.project }} is out\"\nbody = \"See the notes.\"\n",
    ));
    assert_eq!(
        rendered(
            &config,
            &TemplateName::new("herald:release"),
            &Kind::RELEASE
        ),
        (
            "sample-project is out".to_owned(),
            "See the notes.".to_owned()
        )
    );
}

/// A config whose route `kinds` takes from the forge `gate` and the app `ci`
/// to Discord and names no template, with `tables` after it.
fn untemplated(kinds: &str, tables: &str) -> String {
    format!(
        r#"version = 1

[store]
kind = "sqlite"

[destinations.discord]
kind = "discord"
token = {{ secret = "HERALD_DISCORD_TOKEN" }}

[sources.gate]
kind = "github"
repository = "nightworksio/herald"
signals = ["release", "run"]

[apps.ci]
projects = ["herald"]

[kinds.deploy]
description = "A deploy."

[[routes]]
id = "news"
sources = ["gate", "ci"]
{kinds}destination = "discord"
channel = "1566200000000000100"
{tables}"#
    )
}

#[test]
fn a_route_naming_no_template_renders_each_kind_it_takes_by_the_one_herald_ships() {
    let config = loaded(&untemplated("kinds = [\"release\", \"run\"]\n", ""));
    assert_eq!(
        config.routes[0].route.rendering,
        Some(herald_core::Rendering::Kinds(
            [Kind::RELEASE, Kind::RUN]
                .into_iter()
                .map(|kind| (kind.clone(), kind_template(&kind).unwrap().name()))
                .collect()
        ))
    );
    let error = load(
        "herald.toml",
        &untemplated(
            "kinds = [\"release\", \"run\"]\n",
            "\n[templates.\"herald:run\"]\ntitle = \"{{ event.title }}\"\nbody = \"{{ event.attributes.nothing.here }}\"\n",
        ),
        &nothing,
        &crate::common::kinds(),
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("templates.herald:run.body: it does not render a sample run event"),
        "{error}"
    );
}

#[test]
fn a_route_naming_no_template_is_refused_where_herald_ships_none_for_a_kind_it_takes() {
    let error = load(
        "herald.toml",
        &untemplated("", ""),
        &nothing,
        &crate::common::kinds(),
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("routes[0].template: herald ships no template for \"deploy\", which the route takes; give the template the route renders with: template = \"<name>\", or take only kinds herald ships one for"),
        "{error}"
    );
}
