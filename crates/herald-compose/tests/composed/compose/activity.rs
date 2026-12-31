//! What a composed herald keeps in its activity record: each run as what
//! it was composed to do, a serving herald's scheduled rounds as rounds,
//! and nothing where it keeps no record (ADR-0099).

use herald_core::{ActivityDay, RunKind};
use herald_ports::{Activity as _, Keyring, Store};

use super::*;

const POLLED: &str = r#"version = 1
[store]
kind = "deno-kv"
[destinations.discord]
kind = "discord"
token = { secret = "TOKEN" }
[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"
backfill = 1
[[routes]]
id = "releases"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000100"
template = "release"
[templates.release]
title = "{{ event.project }}"
body = "{{ event.body }}"
"#;

const RELEASES: &str = r#"[{"tag_name":"v1.0.0","name":"php-mutation-gate v1.0.0","body":"Added","draft":false,"prerelease":false,"published_at":"2026-10-31T12:00:00Z","html_url":"https://github.com/nightworksio/php-mutation-gate/releases/tag/v1.0.0"}]"#;

struct Recording;

impl<H: Host> Through<H> for Recording {
    type Done = Option<RunKind>;

    fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> impl Future<Output = Option<RunKind>> {
        ready(serving.ports.recorded.map(|recorded| recorded.run))
    }
}

struct Days;

impl<H: Host> Through<H> for Days {
    type Done = Vec<ActivityDay>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Vec<ActivityDay> {
        let activity = serving.ports.store.activity().unwrap();
        activity.activity_days().await.unwrap()
    }
}

fn composed(uses: Uses) -> Composed<'static, Hosting> {
    let config = load(
        "herald.toml",
        POLLED,
        &|_| Err(String::new()),
        &herald_compose::kinds(),
    )
    .unwrap();
    let host = Hosting {
        secrets: FakeSecrets::default().with("TOKEN", "t"),
        answers: Answering::of(vec![
            ("/releases?per_page=30", RELEASES),
            (
                "/repos/nightworksio/php-mutation-gate",
                r#"{"id":1,"name":"php-mutation-gate","full_name":"nightworksio/php-mutation-gate","html_url":"https://github.com/nightworksio/php-mutation-gate","visibility":"public"}"#,
            ),
            ("/channels/1566200000000000100/messages", r#"{"id":"1"}"#),
        ]),
        ..Hosting::default()
    };
    pollster::block_on(Composed::new(host, config, NODE, uses, "test")).unwrap()
}

#[test]
fn each_run_is_kept_as_what_its_herald_was_composed_to_do_and_a_dry_one_keeps_none() {
    for (uses, run) in [
        (Uses::Announces, RunKind::Announce),
        (Uses::Polls, RunKind::Poll),
        (Uses::Serves, RunKind::Server),
        (Uses::Merges, RunKind::Merge),
    ] {
        let recorded = pollster::block_on(composed(uses).run(Recording));
        assert_eq!(recorded, Some(run), "{uses:?}");
    }
    let dry = pollster::block_on(Composed::dry(
        Hosting::default(),
        config("kind = \"deno-kv\""),
        Uses::Announces,
        "dry",
    ))
    .unwrap();
    assert_eq!(pollster::block_on(dry.run(Recording)), None);
}

#[test]
fn a_serving_herald_keeps_what_its_scheduled_poll_announced_as_a_round() {
    for (uses, run) in [(Uses::Serves, RunKind::Round), (Uses::Polls, RunKind::Poll)] {
        let composed = composed(uses);
        let swept = pollster::block_on(composed.poll());
        assert_eq!(swept.len(), 1, "{swept:?}");
        let days = pollster::block_on(composed.run(Days));
        let runs: Vec<RunKind> = days
            .iter()
            .flat_map(|day| &day.entries)
            .map(|entry| entry.run)
            .collect();
        assert_eq!(runs, [run], "{uses:?}: {swept:?}");
    }
}
