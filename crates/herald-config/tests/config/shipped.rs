//! The templates herald ships, one for each kind it announces, named
//! `herald:<kind>` (ADR-0095): each renders every sample of its kind
//! within every destination's limits, and a config's own table of its
//! name replaces it.

use std::fmt::Write as _;

use herald_config::{Config, KIND_TEMPLATES, kind_template, load, samples};
use herald_core::{Context, Kind, RouteId, TemplateName, body_template, title_template};

const EXAMPLE: &str = r#"version = 1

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

[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"
signals = ["release", "run", "alert", "pull-request", "issue", "milestone"]

[sources.image]
kind = "ghcr"
owner = "nightworksio"
token = { secret = "HERALD_GHCR_TOKEN" }

[sources.blog]
kind = "feed"
url = "https://blog.example/feed.xml"

[apps.ci]
projects = ["herald"]

[views.ship]
sources = ["gate"]
release = { milestone = "v2.0" }

[reports.daily]

[rules.nudges]
stages = ["2d"]

[rules.flaky]
flaky = { rerun = true, runs = 2 }

[rules.left]
dequeued = true

[rules.ready]
view = "ship"
release = { ready = true, late = 7 }
"#;

/// Each destination of [`EXAMPLE`] that renders a template, with the keys
/// a route to it gives.
const PLACES: &[(&str, &str)] = &[
    ("discord", "channel = \"1566200000000000100\"\n"),
    ("mastodon", ""),
    ("matrix", "room = \"!room:matrix.example\"\n"),
    ("slack", ""),
    ("teams", ""),
    ("actor", "actor = \"herald\"\n"),
];

/// The source of [`EXAMPLE`] whose events of `kind` a route takes.
fn source(kind: &Kind) -> &'static str {
    match kind.as_str() {
        "package-version" => "image",
        "feed-entry" => "blog",
        "message" => "ci",
        "report" => "daily",
        "nudge" => "nudges",
        "rerun" => "flaky",
        "dequeued" => "left",
        "readiness" => "ready",
        _ => "gate",
    }
}

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn loaded(text: &str) -> Config {
    load("herald.toml", text, &nothing, &crate::common::kinds()).unwrap()
}

/// [`EXAMPLE`] with a route of each kind's shipped template to each
/// destination, with `tables` after them.
fn routed(tables: &str) -> String {
    let mut text = EXAMPLE.to_owned();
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
                source = source(template.kind),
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
            route.route.template.as_ref().map(TemplateName::as_str),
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
                "sample-project: Sample project 1.2.0".to_owned(),
                body.to_owned()
            ),
            (
                "sample-project: Sample project 1.2.0".to_owned(),
                "Severity: sample severity.".to_owned()
            ),
            (
                "sample-project: Sample project 1.2.0".to_owned(),
                "- by sample author\n- sample head into sample base\n- labels: sample labels\n"
                    .to_owned()
            ),
            (
                "sample-project: Sample project 1.2.0".to_owned(),
                "- by sample author\n- labels: sample labels\n".to_owned()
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
