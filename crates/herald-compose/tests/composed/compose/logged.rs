//! What a composed herald's log writes on its host (ADR-0089).

use std::collections::BTreeMap;

use herald_compose::{Composed, LOG_LEVEL, ServingOn, Through, Told};
use herald_config::Uses;
use herald_core::{FilterKey, RouteId, SourceName};
use herald_ports::{Heard, Keyring, Passed, Store};
use herald_testing::{FakeClock, FakeSecrets};
use lunarlight_http::{Http, Method, Request};
use lunarlight_secret::SecretText;

use super::{Hosting, NODE, asked, config};

/// Work that fetches one public address.
struct Fetching;

impl Through<Hosting> for Fetching {
    type Done = u16;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, Hosting, S, K>,
        _: &str,
    ) -> u16 {
        let request = Request::new(
            Method::Get,
            SecretText::plain("https://feeds.example:8443/private/path?token=t"),
        );
        serving
            .public
            .send(request)
            .await
            .map_or(0, |response| response.status)
    }
}

fn debugging(heard: Option<Heard>) -> Composed<'static, Hosting> {
    let host = Hosting {
        vars: BTreeMap::from([(LOG_LEVEL.to_owned(), "debug".to_owned())]),
        heard,
        ..Hosting::default()
    };
    pollster::block_on(Composed::new(
        host,
        config("kind = \"deno-kv\""),
        NODE,
        Uses::Serves,
        "test",
    ))
    .unwrap()
}

#[test]
fn a_composed_herald_at_debug_logs_each_request_by_its_host_alone_and_what_its_store_did() {
    let composed = debugging(None);
    assert_eq!(pollster::block_on(composed.run(Fetching)), 200);
    let lines = composed.log().lines([Told::info("fetched")]);
    assert_eq!(
        lines[..2],
        ["GET feeds.example:8443: 200 in 0 ms", "fetched"]
    );
    assert_eq!(lines.len(), 3);
    assert!(lines[2].starts_with("store deno-kv: "), "{lines:?}");
    assert_eq!(
        composed.log().lines([]),
        ["store deno-kv: no record read or written"]
    );
}

#[test]
fn a_composed_herald_on_a_host_that_hears_its_own_requests_hears_none_again_and_logs_the_host_s() {
    let heard = Heard::hearing(FakeClock::at(jiff::Timestamp::UNIX_EPOCH));
    let composed = debugging(Some(heard.clone()));
    assert_eq!(pollster::block_on(composed.run(Fetching)), 200);
    heard.passed(Passed {
        source: SourceName::new("gate"),
        event: "v1".to_owned(),
        route: RouteId::new("r"),
        by: FilterKey::Versions,
    });
    let lines = composed.log().lines([]);
    assert_eq!(
        lines[0],
        "gate v1: the route r passed it over by its versions"
    );
    assert!(
        lines[1..]
            .iter()
            .all(|line| line.starts_with("store deno-kv: ")),
        "{lines:?}"
    );
}

#[test]
fn a_composed_herald_logs_at_the_level_its_host_names_scrubbing_each_secret_it_read() {
    let token = format!("ghs_{}", "Ab9".repeat(12));
    let host = |level: &str| Hosting {
        vars: BTreeMap::from([(LOG_LEVEL.to_owned(), level.to_owned())]),
        secrets: FakeSecrets::default().with("HERALD_ROUND_SECRET", &token),
        ..Hosting::default()
    };
    let composed = pollster::block_on(Composed::new(
        host("warn"),
        config("kind = \"deno-kv\""),
        NODE,
        Uses::Serves,
        "test",
    ))
    .unwrap();
    let round = asked("POST", "/round/poll", Some(&format!("Bearer {token}")));
    assert_eq!(
        pollster::block_on(composed.reached(&round)).reply.status,
        200
    );
    assert_eq!(
        composed
            .log()
            .lines([Told::info("polled"), Told::warn(format!("echoed {token}")),]),
        ["echoed [REDACTED:HERALD_ROUND_SECRET]"]
    );
    let refused = pollster::block_on(Composed::new(
        host("loud"),
        config("kind = \"deno-kv\""),
        NODE,
        Uses::Serves,
        "test",
    ));
    assert_eq!(
        refused.err(),
        Some(herald_core::Lines::from(
            "HERALD_LOG_LEVEL is \"loud\"; it takes debug, info, warn, error"
        ))
    );
}

#[test]
fn each_request_a_store_s_connection_sends_is_heard_by_what_its_opener_hears_with() {
    let heard = Heard::hearing(FakeClock::at(jiff::Timestamp::UNIX_EPOCH));
    let opener = herald_compose::Opener::new(
        std::sync::Arc::new(Hosting::default()),
        herald_ports::Outbound::default(),
        std::sync::Arc::default(),
        herald_ports::scrubber(herald_config::Log::SCRUB_FROM),
    )
    .hearing(heard.clone());
    let http = herald_kinds::Opening::connect(&opener, "https://store.example").unwrap();
    let request = Request::new(Method::Get, SecretText::plain("https://store.example/k"));
    assert_eq!(
        pollster::block_on(http.send(request)).map(|response| response.status),
        Ok(200)
    );
    assert_eq!(heard.noted().len(), 1);
}
