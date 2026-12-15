//! `[announce]`, `[run]`, `[cli]` and `[log]`: how a run holds and keeps an
//! announcement, how many routes and sources it goes through at once, how
//! many of a source's polls in a row may fail and how long a poll takes
//! work, and what herald's commands print, read with their defaults, and
//! every value they cannot keep named by key.

use std::num::{NonZeroU32, NonZeroUsize};

use herald_config::{Announce, Cli, Level, Log, LogFormat, Run, load};
use jiff::SignedDuration;

const EXAMPLE: &str = r#"version = 1

[store]
kind = "markers"

[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"

[[routes]]
id = "releases"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000100"
template = "release"

[templates.release]
title = "{{ event.project }} {{ event.attributes.version }}"
body = "{{ event.body }}"
"#;

fn nothing(name: &str) -> Result<String, String> {
    Err(format!("{name}: no such file"))
}

#[test]
fn a_run_holds_a_claim_twenty_minutes_and_writes_the_latest_three_times_by_default() {
    let config = load("herald.toml", EXAMPLE, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.announce,
        Announce {
            lease: SignedDuration::from_mins(20),
            latest_attempts: 3,
        }
    );
}

#[test]
fn every_announce_setting_is_read_and_a_mistake_named_by_its_key() {
    let text = format!("{EXAMPLE}\n[announce]\nlease = \"45m\"\nlatest_attempts = 5\n");
    let config = load("herald.toml", &text, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.announce,
        Announce {
            lease: SignedDuration::from_mins(45),
            latest_attempts: 5,
        }
    );
    for (written, key) in [
        ("latest_attempts = 0", "announce.latest_attempts"),
        ("lease = \"soon\"", "announce.lease"),
        ("retries = 2", "retries"),
    ] {
        let error = load(
            "herald.toml",
            &format!("{EXAMPLE}\n[announce]\n{written}\n"),
            &nothing,
            &crate::common::kinds(),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(key), "{error}");
    }
}

#[test]
fn a_run_goes_through_four_routes_and_four_sources_at_once_by_default() {
    let config = load("herald.toml", EXAMPLE, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.run,
        Run {
            routes: NonZeroUsize::new(4).unwrap(),
            sources: NonZeroUsize::new(4).unwrap(),
            failing_polls: NonZeroU32::new(3).unwrap(),
            deadline: SignedDuration::from_mins(15),
        }
    );
    assert_eq!(config.run, Run::default());
}

#[test]
fn every_run_setting_is_read_and_a_mistake_named_by_its_key() {
    let text = format!(
        "{EXAMPLE}\n[run]\nroutes = 1\nsources = 9\nfailing_polls = 12\ndeadline = \"5m\"\n"
    );
    let config = load("herald.toml", &text, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.run,
        Run {
            routes: NonZeroUsize::MIN,
            sources: NonZeroUsize::new(9).unwrap(),
            failing_polls: NonZeroU32::new(12).unwrap(),
            deadline: SignedDuration::from_mins(5),
        }
    );
    for (written, key) in [
        ("routes = 0", "run.routes"),
        ("sources = 0", "run.sources"),
        ("failing_polls = 0", "run.failing_polls"),
        (
            "failing_polls = 13",
            "run.failing_polls: make it at most 12, four times its default",
        ),
        ("deadline = \"soon\"", "run.deadline"),
        ("deadline = \"10s\"", "run.deadline: no source would start"),
        ("jobs = 2", "jobs"),
    ] {
        let error = load(
            "herald.toml",
            &format!("{EXAMPLE}\n[run]\n{written}\n"),
            &nothing,
            &crate::common::kinds(),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(key), "{error}");
    }
}

#[test]
fn the_commands_withhold_private_rows_unless_the_cli_setting_says_their_output_is_private() {
    let config = load("herald.toml", EXAMPLE, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(config.cli, Cli { private: false });
    let text = format!("{EXAMPLE}\n[cli]\nprivate = true\n");
    let config = load("herald.toml", &text, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(config.cli, Cli { private: true });
    for (written, key) in [
        ("private = \"yes\"", "cli.private"),
        ("advisories = true", "advisories"),
    ] {
        let error = load(
            "herald.toml",
            &format!("{EXAMPLE}\n[cli]\n{written}\n"),
            &nothing,
            &crate::common::kinds(),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(key), "{error}");
    }
}

#[test]
fn the_log_s_settings_are_read_and_a_mistake_named_by_its_key() {
    let config = load("herald.toml", EXAMPLE, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(config.log, Log::default());
    assert_eq!(
        Log::default(),
        Log {
            level: Level::Info,
            format: LogFormat::Text,
            scrub_from: NonZeroUsize::new(8).unwrap(),
            scrub_warn_past: NonZeroUsize::new(4096).unwrap(),
        }
    );
    let text = format!(
        "{EXAMPLE}\n[log]\nlevel = \"warn\"\nformat = \"json\"\nscrub_from = 4\nscrub_warn_past = 100\n"
    );
    let config = load("herald.toml", &text, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.log,
        Log {
            level: Level::Warn,
            format: LogFormat::Json,
            scrub_from: NonZeroUsize::new(4).unwrap(),
            scrub_warn_past: NonZeroUsize::new(100).unwrap(),
        }
    );
    let scrubber = config.log.scrubber();
    for index in 0..=100 {
        scrubber.keep(&lunarlight_secret::Secret::named(
            "MANY",
            format!("value-{index:03}"),
        ));
    }
    assert_eq!(scrubber.crowded(), Some(101));
    let text = format!("{EXAMPLE}\n[log]\nlevel = \"error\"\n");
    let config = load("herald.toml", &text, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(config.log.level, Level::Error);
    for (written, key) in [
        ("level = \"trace\"", "log.level"),
        ("format = \"yaml\"", "log.format"),
        ("scrub_from = 0", "log.scrub_from"),
        ("scrub_warn_past = 0", "log.scrub_warn_past"),
        ("colour = true", "colour"),
    ] {
        let error = load(
            "herald.toml",
            &format!("{EXAMPLE}\n[log]\n{written}\n"),
            &nothing,
            &crate::common::kinds(),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(key), "{error}");
    }
}

#[test]
fn a_level_and_a_format_are_named_as_the_config_writes_them() {
    assert!(Level::Debug < Level::Info && Level::Info < Level::Warn && Level::Warn < Level::Error);
    for level in Level::ALL {
        assert_eq!(Level::named(level.name()), Some(level));
    }
    assert_eq!(
        Level::ALL.map(Level::name),
        ["debug", "info", "warn", "error"]
    );
    assert_eq!(Level::named("trace"), None);
    for format in LogFormat::ALL {
        assert_eq!(LogFormat::named(format.name()), Some(format));
    }
    assert_eq!(LogFormat::ALL.map(LogFormat::name), ["text", "json"]);
    assert_eq!(LogFormat::named("yaml"), None);
}
