//! The config `herald preview --destination` renders against (ADR-0095
//! decision 3): one destination of a kind, reached the way the kind is
//! previewed, and a route to it of each kind herald announces, each
//! naming that kind's shipped template.

use std::fmt::Write as _;

use herald_core::{Kind, KindSpecs};
use herald_kinds::{Key, Lands, Written};

use crate::kinds::Kinds;
use crate::shipped::KIND_TEMPLATES;

/// The sources, app, view, report and rules whose events are, together,
/// every kind herald announces.
pub const ANNOUNCING: &str = r#"[sources.gate]
kind = "github"
repository = "nightworksio/herald"
signals = ["release", "run", "alert", "pull-request", "issue", "milestone", "deployment"]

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

/// The source of [`ANNOUNCING`] whose events of each kind a route takes
/// where it is not the forge's.
const ANNOUNCED_BY: &[(Kind, &str)] = &[
    (Kind::PACKAGE_VERSION, "image"),
    (Kind::FEED_ENTRY, "blog"),
    (Kind::MESSAGE, "ci"),
    (Kind::REPORT, "daily"),
    (Kind::NUDGE, "nudges"),
    (Kind::RERUN, "flaky"),
    (Kind::DEQUEUED, "left"),
    (Kind::READINESS, "ready"),
];

/// The source of [`ANNOUNCING`] announcing every kind no other does.
const FORGE: &str = "gate";

/// The source of [`ANNOUNCING`] whose events of `kind` a route takes.
#[must_use]
pub fn announcing(kind: &Kind) -> &'static str {
    ANNOUNCED_BY
        .iter()
        .find(|(of, _)| of == kind)
        .map_or(FORGE, |(_, source)| source)
}

/// The config of one destination of kind `name`, `[destinations.<name>]`,
/// reached the way the kind is previewed, each question answered by its
/// default or else its example; [`ANNOUNCING`]; and a route `<kind>` of
/// each kind herald announces to it, naming `herald:<kind>`, saying its
/// place is public where the kind belongs in private places. None where
/// `kinds` holds no kind `name` that renders a template.
#[must_use]
pub fn destined(name: &str, kinds: &Kinds) -> Option<String> {
    let variant = kinds.preview(name)?;
    let answers: Vec<String> = variant
        .asks
        .iter()
        .map(|ask| ask.answer.default().unwrap_or(ask.example).to_owned())
        .collect();
    let keys = variant.written(&answers);
    let landing = |lands: Lands| -> String {
        keys.iter()
            .filter(|key| key.lands == lands)
            .map(line)
            .collect()
    };
    let routed = landing(Lands::Route);
    let mut text = format!(
        "version = 1\n\n[store]\nkind = \"sqlite\"\n\n[destinations.{name}]\nkind = {}\n{}\n{ANNOUNCING}",
        quoted(name),
        landing(Lands::Destination),
    );
    let specs = KindSpecs::default();
    for template in KIND_TEMPLATES {
        let kind = template.kind;
        let public = if specs.get(kind).is_some_and(|spec| spec.private) {
            "private = false\n"
        } else {
            ""
        };
        let _ = write!(
            text,
            "\n[[routes]]\nid = {id}\nsources = [{source}]\nkinds = [{id}]\ndestination = {destination}\ntemplate = {template}\n{public}{routed}",
            id = quoted(kind.as_str()),
            source = quoted(announcing(kind)),
            destination = quoted(name),
            template = quoted(template.name().as_str()),
        );
    }
    Some(text)
}

/// `key` as a line of its table.
fn line(key: &Key) -> String {
    match &key.value {
        Written::Secret(secret) => format!("{} = {{ secret = {} }}\n", key.key, quoted(secret)),
        Written::Text(text) => format!("{} = {}\n", key.key, quoted(text)),
    }
}

/// `text` as a TOML basic string, which JSON's string escapes are.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}
