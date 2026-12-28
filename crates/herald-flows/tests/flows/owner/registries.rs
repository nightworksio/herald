use herald_config::{Config, Source, Uses};
use herald_core::SourceName;
use herald_flows::{Sweep, prepare};
use herald_sources_registry::{Registry, RegistryOptions, RegistrySource};
use herald_testing::FakeMacs;
use serde_json::json;

use super::{ETAG, first, polled};
use crate::harness::*;

fn namespaced(registry: Registry, options: RegistryOptions) -> Config {
    let mut config = config("");
    config.sources.insert(
        SourceName::new("gate"),
        Source::new(RegistrySource {
            registry,
            options,
            fitted: None,
        }),
    );
    config
}

const LISTING: &str = "/namespaces/acme/repositories?page_size=100";

fn tags(repository: &str) -> String {
    format!("/namespaces/acme/repositories/{repository}/tags?page_size=30&ordering=last_updated")
}

#[test]
fn a_registry_namespace_is_listed_and_each_package_polled_as_an_owner_s_members_are() {
    let store = healthy();
    let config = namespaced(
        Registry::DockerHub,
        RegistryOptions {
            namespace: Some("acme".to_owned()),
            exclude: vec!["old".to_owned()],
            ..RegistryOptions::default()
        },
    );
    let listing = json!({"results": [
        {"name": "api", "namespace": "acme", "is_private": false},
        {"name": "old", "namespace": "acme", "is_private": false},
    ], "next": null})
    .to_string();
    let pushed = json!({"results": [{"name": "1.0", "tag_last_pushed": "2026-10-31T12:00:00Z"}]})
        .to_string();
    let script = Script::answering(&[(LISTING, 200, &listing), (&tags("api"), 200, &pushed)])
        .headed(&[ETAG]);
    assert_eq!(
        polled(&config, &store, &script, NOON),
        [
            (
                None,
                Sweep::Listed {
                    members: 1,
                    joined: vec!["acme/api".to_owned()],
                    left: Vec::new(),
                }
            ),
            (Some("acme/api".to_owned()), first(1)),
        ]
    );
    let refused = Script::answering(&[(LISTING, 500, "{}")]);
    assert!(matches!(
        polled(&config, &store, &refused, NOON)[0],
        (None, Sweep::Stopped(_))
    ));
    let unchanged = Script::answering(&[(LISTING, 200, &listing), (&tags("api"), 304, "")]);
    assert_eq!(
        polled(&config, &store, &unchanged, NOON)[1],
        (Some("acme/api".to_owned()), Sweep::Unchanged)
    );
}

#[test]
fn a_packagist_vendor_reaches_its_listing_api_beside_its_registry_through_one_connection() {
    let mut config = namespaced(
        Registry::Packagist,
        RegistryOptions {
            vendor: Some("acme".to_owned()),
            ..RegistryOptions::default()
        },
    );
    config.sources.insert(
        SourceName::new("again"),
        Source::new(RegistrySource {
            registry: Registry::Packagist,
            options: RegistryOptions {
                vendor: Some("other".to_owned()),
                ..RegistryOptions::default()
            },
            fitted: None,
        }),
    );
    let prepared =
        pollster::block_on(prepare(&config, &secrets(), &FakeMacs, Uses::Polls)).unwrap();
    let mut bases = Vec::new();
    prepared
        .connect(|base| {
            bases.push(base.to_string());
            Ok::<_, ()>(())
        })
        .unwrap();
    assert_eq!(
        bases
            .iter()
            .filter(|base| *base == "https://repo.packagist.org, https://packagist.org")
            .count(),
        1
    );
    let store = healthy();
    let script = Script::answering(&[
        (
            "https://packagist.org/packages/list.json?vendor=other",
            200,
            r#"{"packageNames":[]}"#,
        ),
        (
            "https://packagist.org/packages/list.json?vendor=acme",
            200,
            r#"{"packageNames":[]}"#,
        ),
    ]);
    let swept = super::polled_within(&config, &store, &script, NOON, None);
    assert_eq!(swept.len(), 2);
}

fn doctored_online(config: &Config, script: &Script) -> herald_flows::Findings {
    let prepared = pollster::block_on(prepare(
        config,
        &crate::harness::secrets(),
        &FakeMacs,
        Uses::Polls,
    ))
    .unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    pollster::block_on(herald_flows::online(
        &connected,
        (&FakeMacs, NOON),
        (
            &herald_ports::Unstreamed,
            &herald_testing::FakeClock::at(NOON),
            None,
        ),
        None,
    ))
}

#[test]
fn doctor_online_names_a_missing_package_as_a_note_where_its_source_waits_and_a_gap_elsewhere() {
    let missing = || {
        Script::answering(&[
            ("/users/@me", 200, r#"{"id":"99"}"#),
            (
                "/channels/1566200000000000100",
                200,
                r#"{"id":"1566200000000000100","guild_id":"1","type":5}"#,
            ),
            ("/crates/gate/versions?per_page=30&sort=date", 404, "{}"),
        ])
    };
    let named = |unpublished| {
        namespaced(
            Registry::CratesIo,
            RegistryOptions {
                package: Some("gate".to_owned()),
                unpublished,
                ..RegistryOptions::default()
            },
        )
    };
    let waiting = doctored_online(
        &named(Some(herald_sources_registry::Unpublished::Wait)),
        &missing(),
    );
    assert_eq!(waiting.gaps, []);
    let sourced: Vec<&String> = waiting
        .notes
        .iter()
        .filter(|note| note.starts_with("The source "))
        .collect();
    assert_eq!(
        sourced,
        [
            "The source gate: crates-io has no package gate yet; the source waits for its first version up to 30d from the poll that first finds it missing."
        ]
    );
    let failing = doctored_online(&named(None), &missing());
    assert_eq!(
        failing.gaps,
        [herald_flows::Gap {
            feature: "reading the source \"gate\"".to_owned(),
            key: "sources.gate.package".to_owned(),
            why: "crates-io has no package gate; check package, or set unpublished = \"wait\" where its first version is still to come".to_owned(),
            first_layer: None,
        }]
    );
}
