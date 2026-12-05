//! What doctor says of what the config keeps off: each route, board and
//! merge queue, by name.

use herald_config::load;
use herald_flows::doctor;

use super::layer;
use crate::harness::*;

#[test]
fn doctor_names_each_route_board_and_merge_queue_kept_off() {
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
channel = "1566200000000000100"
template = "herald:release"
off = true
[boards.queue]
destination = "discord"
channel = "1566200000000000100"
off = true
[merge_queues.main]
source = "gate"
branch = "main"
off = true
"#;
    let config = load(
        "herald.toml",
        text,
        &|_| Err("no file".to_owned()),
        &kinds(),
    )
    .unwrap();
    let here = layer(&["sqlite"]);
    let notes = doctor(
        &config,
        &here,
        std::slice::from_ref(&here),
        &herald_flows::Here::default(),
    )
    .notes;
    for said in [
        "The route news is off: it is loaded and checked, and announces nothing.",
        "The board queue is off: it is loaded and checked, and neither reads its view nor posts its report.",
        "The merge queue main is off: it is loaded and checked, and takes no step.",
    ] {
        assert!(notes.iter().any(|note| note == said), "{said}: {notes:#?}");
    }
}
