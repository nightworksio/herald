//! `[http]`: how herald's own requests reach the services a config names,
//! read with its defaults, and every value it cannot keep named by key.

use std::time::Duration;

use herald_config::load;
use herald_ports::Outbound;
use jiff::SignedDuration;
use lunarlight_egress::{Proxy, Roots};
use lunarlight_pace::Retry;
use lunarlight_secret::SecretText;

const EXAMPLE: &str = r#"version = 1

[store]
kind = "git-branch"
key = { secret = "HERALD_STORE_KEY" }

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

const CA: &str = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n";

fn files(name: &str) -> Result<String, String> {
    match name {
        "ca.pem" => Ok(CA.to_owned()),
        "notes.txt" => Ok("not a certificate".to_owned()),
        _ => Err(format!("{name}: no such file")),
    }
}

fn errors(text: &str) -> String {
    load("herald.toml", text, &files, &crate::common::kinds())
        .unwrap_err()
        .to_string()
}

#[test]
fn a_config_without_an_http_table_keeps_the_standard_bounds() {
    let config = load("herald.toml", EXAMPLE, &files, &crate::common::kinds()).unwrap();
    assert_eq!(config.http, Outbound::STANDARD);
    assert_eq!(config.http.connect, SignedDuration::from_secs(10));
    assert_eq!(config.http.total, SignedDuration::from_secs(30));
    assert_eq!(config.http.proxy, Proxy::Environment);
    assert_eq!(config.http.roots, None);
    assert_eq!(config.http.body, 32 << 20);
    assert_eq!(
        config.http.retry,
        Retry {
            attempts: 3,
            wait: Duration::from_secs(1),
            longest: Duration::from_mins(1),
            timed_out: true,
            reset: false,
        }
    );
}

#[test]
fn every_http_setting_is_read() {
    let config = load(
            "herald.toml",
            &format!("{EXAMPLE}\n[http]\nconnect = \"3s\"\ntotal = \"1m\"\nproxy = \"https://proxy.example:3128\"\nca_file = \"ca.pem\"\nbody = \"64MiB\"\nretries = 5\nretry_wait = \"2s\"\nretry_after = \"3m\"\n"),
            &files, &crate::common::kinds(),
        )
        .unwrap();
    assert_eq!(
        config.http,
        Outbound {
            connect: SignedDuration::from_secs(3),
            total: SignedDuration::from_mins(1),
            proxy: Proxy::At(SecretText::plain("https://proxy.example:3128")),
            roots: Some(Roots {
                origin: "ca.pem".to_owned(),
                pem: CA.to_owned(),
            }),
            body: 64 << 20,
            retry: Retry {
                attempts: 6,
                wait: Duration::from_secs(2),
                longest: Duration::from_mins(3),
                timed_out: true,
                reset: false,
            },
        }
    );
    for (written, proxy) in [("environment", Proxy::Environment), ("none", Proxy::Direct)] {
        let config = load(
            "herald.toml",
            &format!("{EXAMPLE}\n[http]\nproxy = \"{written}\"\n"),
            &files,
            &crate::common::kinds(),
        )
        .unwrap();
        assert_eq!(config.http.proxy, proxy);
    }
}

#[test]
fn a_value_herald_cannot_keep_is_named_by_its_key() {
    let slow = errors(&format!(
        "{EXAMPLE}\n[http]\nconnect = \"1m\"\ntotal = \"30s\"\n"
    ));
    assert!(slow.contains("http.connect"), "{slow}");
    assert!(slow.contains("make connect at most total"), "{slow}");
    let even = load(
        "herald.toml",
        &format!("{EXAMPLE}\n[http]\nconnect = \"30s\"\ntotal = \"30s\"\n"),
        &files,
        &crate::common::kinds(),
    )
    .unwrap();
    assert_eq!(even.http.connect, even.http.total);
    let socks = errors(&format!("{EXAMPLE}\n[http]\nproxy = \"socks5://proxy\"\n"));
    assert!(socks.contains("http.proxy"), "{socks}");
    assert!(socks.contains("socks5://proxy\" is no proxy"), "{socks}");
    let absent = errors(&format!("{EXAMPLE}\n[http]\nca_file = \"absent.pem\"\n"));
    assert!(absent.contains("http.ca_file"), "{absent}");
    assert!(absent.contains("absent.pem: no such file"), "{absent}");
    let plain = errors(&format!("{EXAMPLE}\n[http]\nca_file = \"notes.txt\"\n"));
    assert!(
        plain.contains("notes.txt holds no PEM certificate"),
        "{plain}"
    );
    let wide = errors(&format!("{EXAMPLE}\n[http]\nbody = \"129MiB\"\n"));
    assert!(
        wide.contains("http.body: make it at most \"128MiB\", four times its default"),
        "{wide}"
    );
    for (written, said) in [
        (
            "retries = 9",
            "http.retries: make it at most 8, four times its default",
        ),
        (
            "retry_wait = \"5s\"",
            "http.retry_wait: make it at most \"4s\", four times its default",
        ),
        (
            "retry_after = \"5m\"",
            "http.retry_after: make it at most \"4m\", four times its default",
        ),
    ] {
        let wide = errors(&format!("{EXAMPLE}\n[http]\n{written}\n"));
        assert!(wide.contains(said), "{wide}");
    }
    let none = load(
        "herald.toml",
        &format!("{EXAMPLE}\n[http]\nretries = 0\n"),
        &files,
        &crate::common::kinds(),
    )
    .unwrap();
    assert_eq!(none.http.retry.attempts, 1);
    let unknown = errors(&format!("{EXAMPLE}\n[http]\nredirects = 3\n"));
    assert!(unknown.contains("redirects"), "{unknown}");
}
