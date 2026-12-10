//! What each run reads of the config: a command that reads what herald
//! keeps reads no secret beside its store's, one that reads its sources
//! reads theirs and its models' too, and a run that announces reads every
//! secret it sends or signs with (ADR-0006).

use std::collections::BTreeSet;

use herald_config::{Config, Uses, load};

const ROUTED: &str = r#"[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[markers]
key = { secret = "HERALD_MARKER_SECRET" }

[sources.gate]
kind = "github"
repository = "o/r"
token = { secret = "HERALD_READ" }

[models.jev]
kind = "typesafe"
model = "jev-1.14.0"
key = { secret = "HERALD_TYPESAFE_KEY" }

[templates.t]
title = "{{ event.title }}"
body = "{{ event.body }}"

[[routes]]
id = "releases"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000900"
template = "t"
"#;

const FEDERATED: &str = "[federation]\ndomain = \"owner.example\"\nkeys = [{ secret = \"HERALD_FEDERATION_KEY\" }]\n\n[federation.pages]\nurl = \"https://owner.example\"\n";

fn loaded(store: &str, rest: &str) -> Config {
    load(
        "herald.toml",
        &format!("version = 1\n\n[store]\n{store}\n\n{ROUTED}\n{rest}"),
        &|_| Err("no file".to_owned()),
        &crate::common::kinds(),
    )
    .unwrap()
}

fn used(config: &Config, uses: Uses) -> Vec<&str> {
    config.secrets_used(uses).into_iter().collect()
}

#[test]
fn a_command_that_reads_what_herald_keeps_reads_no_secret_beside_its_store_s() {
    let config = loaded("kind = \"sqlite\"", FEDERATED);
    assert_eq!(used(&config, Uses::Keeps), Vec::<&str>::new());
    assert_eq!(config.sources_used(Uses::Keeps).count(), 0);
    assert!(!config.reaches_destinations(Uses::Keeps));
    assert_eq!(
        used(&config, Uses::Reads),
        ["HERALD_READ", "HERALD_TYPESAFE_KEY"]
    );
    assert_eq!(config.sources_used(Uses::Reads).count(), 1);
    assert!(!config.reaches_destinations(Uses::Reads));
    assert_eq!(
        used(&config, Uses::Announces),
        [
            "GITHUB_TOKEN",
            "HERALD_DISCORD_TOKEN",
            "HERALD_FEDERATION_KEY",
            "HERALD_MARKER_SECRET"
        ]
    );
    assert_eq!(
        used(&config, Uses::Polls),
        [
            "GITHUB_TOKEN",
            "HERALD_DISCORD_TOKEN",
            "HERALD_FEDERATION_KEY",
            "HERALD_MARKER_SECRET",
            "HERALD_READ",
            "HERALD_TYPESAFE_KEY"
        ]
    );
}

#[test]
fn a_command_reads_each_destination_s_credential_where_its_store_is_herald_s_own_posts() {
    let config = loaded("kind = \"markers\"", "");
    let kept = ["HERALD_DISCORD_TOKEN", "HERALD_MARKER_SECRET"];
    assert_eq!(used(&config, Uses::Keeps), kept);
    assert!(config.reaches_destinations(Uses::Keeps));
    let read: BTreeSet<&str> = config.secrets_used(Uses::Reads);
    assert_eq!(
        read,
        BTreeSet::from(["HERALD_READ", "HERALD_TYPESAFE_KEY"])
            .union(&BTreeSet::from(kept))
            .copied()
            .collect()
    );
    assert!(config.reaches_destinations(Uses::Reads));
    assert!(!config.reaches_destinations(Uses::Merges));
}

#[test]
fn a_command_announces_nothing_and_only_one_that_reads_its_sources_asks_a_model() {
    for uses in [Uses::Reads, Uses::Keeps] {
        assert!(!uses.announces() && !uses.registers(), "{uses:?}");
    }
    assert!(Uses::Reads.asks() && !Uses::Keeps.asks());
    assert!(Uses::Polls.registers() && Uses::Serves.registers());
    assert!(!Uses::Announces.registers() && !Uses::Merges.registers());
}
