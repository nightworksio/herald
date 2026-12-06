//! What doctor says of each value still to fill: its key, its placeholder
//! and what no run reads until it is filled; and of each value read from
//! the host's environment.

use herald_config::{Files, Unread, Within, load, load_with};
use herald_flows::doctor;

use super::layer;
use crate::harness::*;

#[test]
fn doctor_lists_each_value_still_to_fill_with_what_waits_for_it() {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }
[sources.gate]
kind = "github"
repository = "o/gate"
[[routes]]
id = "news"
sources = ["gate"]
destination = "discord"
channel = "<the news channel's id>"
template = "herald:release"
"#;
    let config = load(
        "herald.toml",
        text,
        &|_| Err("no file".to_owned()),
        &kinds(),
    )
    .unwrap();
    let here = layer(&["sqlite"]);
    let findings = doctor(
        &config,
        &here,
        std::slice::from_ref(&here),
        &herald_flows::Here::default(),
    );
    assert_eq!(
        findings.unfilled,
        [
            "routes[0].channel is still to fill: \"<the news channel's id>\"; the route news runs once it is."
        ]
    );
}

/// A host giving no file and one variable, `TITLE`.
struct Titled;

impl Files for Titled {
    fn read(&self, _: &str, _: Within<'_>) -> Result<String, Unread> {
        Err(Unread::Failed("no file".to_owned()))
    }

    fn read_inside(&self, _: &str) -> Result<String, String> {
        Err("no file".to_owned())
    }

    fn variable(&self, name: &str) -> Option<String> {
        (name == "TITLE").then(|| "Releases".to_owned())
    }
}

#[test]
fn doctor_notes_each_value_read_from_a_variable_set_and_lists_one_not_set_as_still_to_fill() {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }
[sources.gate]
kind = "github"
repository = "o/gate"
[[routes]]
id = "news"
sources = ["gate"]
destination = "discord"
channel = { env = "NEWS_CHANNEL" }
template = "titled"
[templates.titled]
title = { env = "TITLE" }
body = "Out now."
"#;
    let config = load_with("herald.toml", text, &Titled, &kinds()).unwrap();
    let here = layer(&["sqlite"]);
    let findings = doctor(
        &config,
        &here,
        std::slice::from_ref(&here),
        &herald_flows::Here::default(),
    );
    assert!(
        findings
            .notes
            .contains(&"templates.titled.title is read from the variable TITLE.".to_owned()),
        "{:?}",
        findings.notes
    );
    assert_eq!(
        findings.unfilled,
        [
            "routes[0].channel is still to fill: it reads the variable NEWS_CHANNEL, which is not set; the route news runs once it is."
        ]
    );
}
