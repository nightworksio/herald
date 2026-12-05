//! What doctor says of each value still to fill: its key, its placeholder
//! and what no run reads until it is filled.

use herald_config::load;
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
