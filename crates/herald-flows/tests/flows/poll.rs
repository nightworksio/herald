use std::collections::{BTreeMap, BTreeSet};

use herald_config::{Config, Source, Uses};
use herald_core::{Cursor, Identity, Signal, SourceName};
use herald_flows::{
    Fresh, Outcome, Ports, PrepareError, Remembered, Stop, Sweep, UnreadSecret, poll, prepare,
};
use herald_ports::{Announcements, Cursors};
use herald_sources_feed::FeedOptions;
use herald_sources_forge::{ForgeSource, SourceOptions};
use herald_sources_registry::{Registry, RegistryOptions, RegistrySource};
use herald_testing::{FakeClock, FakeMacs};
use lunarlight_http::Headers;
use lunarlight_secret::SecretError;

use crate::harness::*;

const RELEASES: &str = "/repos/nightworksio/php-mutation-gate/releases?per_page=30";
const REPOSITORY: (&str, u16, &str) = (
    "/repos/nightworksio/php-mutation-gate",
    200,
    r#"{"id":1,"name":"php-mutation-gate","full_name":"nightworksio/php-mutation-gate","html_url":"https://github.com/nightworksio/php-mutation-gate","visibility":"public"}"#,
);
const ETAG: (&str, &str) = ("etag", "W/\"2\"");
const VERSIONS: &str = "/crates/gate/versions?per_page=30&sort=date";
const FEED: &str = "https://blog.example/feed.xml";

fn releases(versions: &[&str]) -> String {
    let releases: Vec<serde_json::Value> = versions
        .iter()
        .map(|version| {
            serde_json::json!({
                "tag_name": version,
                "name": format!("php-mutation-gate {version}"),
                "body": "## Added",
                "draft": false,
                "prerelease": false,
                "published_at": "2026-10-31T12:00:00Z",
                "html_url": format!("https://github.com/nightworksio/php-mutation-gate/releases/tag/{version}"),
            })
        })
        .collect();
    serde_json::Value::Array(releases).to_string()
}

pub(crate) fn announced() -> [(&'static str, u16, &'static str); 6] {
    [POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]
}

/// `config` with its first source's forge options changed by `change`.
fn forged(config: &mut Config, change: impl FnOnce(&mut SourceOptions)) {
    if let Some(source) = config.sources.values_mut().next()
        && let Some(mut forged) = source.of::<ForgeSource>().cloned()
    {
        change(&mut forged.options);
        *source = Source::new(forged);
    }
}

fn backfilled(mut config: Config, backfill: usize) -> Config {
    forged(&mut config, |options| {
        options.backfill = backfill;
    });
    config
}

fn swept(config: &Config, store: &Failing, script: &Script) -> Sweep {
    swept_with(config, store, script, &secrets())
}

fn swept_with(
    config: &Config,
    store: &Failing,
    script: &Script,
    secrets: &herald_testing::FakeSecrets,
) -> Sweep {
    swept_within(
        config,
        store,
        script,
        secrets,
        herald_flows::Budget::UNBOUNDED,
    )
}

fn swept_within(
    config: &Config,
    store: &Failing,
    script: &Script,
    secrets: &herald_testing::FakeSecrets,
    budget: herald_flows::Budget<'_>,
) -> Sweep {
    let prepared = pollster::block_on(prepare(config, secrets, &FakeMacs, Uses::Polls)).unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let clock = FakeClock::at(NOON);
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store,
        clock: &clock,
        signer: &FakeMacs,
        budget,
    };
    let mut swept = pollster::block_on(poll(
        config,
        &connected,
        &ports,
        &herald_testing::FakeVerifier,
        "r1",
    ));
    assert_eq!(swept.len(), 1);
    let swept = swept.remove(0);
    assert_eq!(swept.source, SourceName::new("gate"));
    swept.outcome
}

fn cursor(store: &Failing) -> Option<Cursor> {
    pollster::block_on(store.inner.cursor(&SourceName::new("gate")))
        .unwrap()
        .map(|record| record.value)
}

fn seen(versions: &[&str]) -> Vec<Identity> {
    versions
        .iter()
        .map(|version| Identity::new(format!("github.com/1/{version}")))
        .collect()
}

#[test]
fn a_first_poll_remembers_what_it_finds_and_a_later_one_announces_only_what_is_new() {
    let store = healthy();
    let config = config("");
    let two = releases(&["v2", "v1"]);
    let first = Script::answering(&[(RELEASES, 200, &two), REPOSITORY]).headed(&[ETAG]);
    assert_eq!(
        swept(&config, &store, &first),
        Sweep::Polled {
            first: true,
            begun: BTreeSet::new(),
            cut: false,
            found: 2,
            announced: Vec::new(),
            cursor: Remembered::Advanced,
            remembers: 2,
        }
    );
    assert_eq!(
        cursor(&store),
        Some(Cursor {
            seen: seen(&["v2", "v1"]),
            etag: Some("W/\"2\"".to_owned()),
            project: Some("php-mutation-gate".to_owned()),
            polled: BTreeSet::from([Signal::Release]),
            reached: BTreeMap::from([(
                "release".to_owned(),
                "2026-10-31T12:00:00Z".parse().unwrap()
            )]),
            signals_began: BTreeMap::from([(
                Signal::Release,
                "2026-10-31T12:00:00Z".parse().unwrap()
            )]),
            ..Cursor::default()
        })
    );
    let unchanged = Script::answering(&[(RELEASES, 304, "")]);
    assert_eq!(swept(&config, &store, &unchanged), Sweep::Unchanged);
    let three = releases(&["v3", "v2", "v1"]);
    let mut answers = vec![(RELEASES, 200, three.as_str()), REPOSITORY];
    answers.extend(announced());
    let Sweep::Polled {
        first,
        found,
        announced,
        cursor: remembered,
        remembers,
        ..
    } = swept(&config, &store, &Script::answering(&answers))
    else {
        panic!("the source was not polled");
    };
    assert_eq!(
        (first, found, remembered, remembers),
        (false, 3, Remembered::Advanced, 3)
    );
    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].event.version(), Some("v3"));
    assert_eq!(
        announced[0].announced[0].outcome,
        Outcome::Sent { steps: all() }
    );
    assert_eq!(cursor(&store).unwrap().seen, seen(&["v3", "v2", "v1"]));
}

#[test]
fn backfill_announces_the_newest_on_the_first_poll_the_oldest_first() {
    let store = healthy();
    let body = releases(&["v3", "v2", "v1"]);
    let mut answers = vec![(RELEASES, 200, body.as_str()), REPOSITORY];
    answers.extend(announced());
    answers.extend(announced().into_iter().filter(|answer| *answer != WHO));
    let Sweep::Polled { announced, .. } = swept(
        &backfilled(config(""), 2),
        &store,
        &Script::answering(&answers),
    ) else {
        panic!("the source was not polled");
    };
    let versions: Vec<_> = announced
        .iter()
        .map(|fresh: &Fresh| fresh.event.version())
        .collect();
    assert_eq!(versions, [Some("v2"), Some("v3")]);
}

#[test]
fn a_route_that_stops_leaves_the_cursor_so_the_next_poll_offers_the_event_again() {
    let store = healthy();
    let known = Cursor {
        seen: seen(&["v1"]),
        ..Cursor::default()
    };
    pollster::block_on(
        store
            .inner
            .put_cursor(&SourceName::new("gate"), &known, None),
    )
    .unwrap();
    let body = releases(&["v2", "v1"]);
    let script = Script::answering(&[
        (RELEASES, 200, &body),
        REPOSITORY,
        (
            "/channels/1566200000000000100/messages",
            403,
            r#"{"code":50013,"message":"Missing Permissions"}"#,
        ),
    ]);
    let Sweep::Polled {
        announced,
        cursor: remembered,
        ..
    } = swept(&config(""), &store, &script)
    else {
        panic!("the source was not polled");
    };
    assert_eq!(remembered, Remembered::Kept);
    assert!(matches!(
        announced[0].announced[0].outcome,
        Outcome::Stopped { .. }
    ));
    assert_eq!(cursor(&store), Some(known));
}

fn faulty(fault: Fault) -> Failing {
    Failing { fault, ..healthy() }
}

#[test]
fn a_poll_on_a_store_that_keeps_no_latest_announces_and_moves_its_cursor_keeping_no_latest() {
    let store = faulty(Fault::KeepsNoLatest);
    let known = Cursor {
        seen: seen(&["v1"]),
        ..Cursor::default()
    };
    pollster::block_on(
        store
            .inner
            .put_cursor(&SourceName::new("gate"), &known, None),
    )
    .unwrap();
    let body = releases(&["v2", "v1"]);
    let mut answers = vec![(RELEASES, 200, body.as_str()), REPOSITORY];
    answers.extend(announced());
    let Sweep::Polled {
        announced,
        cursor: remembered,
        ..
    } = swept(&config(""), &store, &Script::answering(&answers))
    else {
        panic!("the source was not polled");
    };
    assert_eq!(remembered, Remembered::Advanced);
    assert_eq!(
        announced[0].announced[0].outcome,
        Outcome::Sent { steps: all() }
    );
    assert_eq!(cursor(&store).unwrap().seen, seen(&["v2", "v1"]));
    assert!(
        pollster::block_on(store.inner.latest("php-mutation-gate"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_cursor_that_cannot_be_written_or_moved_first_by_another_run_says_so() {
    let body = releases(&["v1"]);
    let answers = [(RELEASES, 200, body.as_str()), REPOSITORY];
    let unwritten = swept(
        &config(""),
        &faulty(Fault::WritesCursors),
        &Script::answering(&answers),
    );
    assert!(
        matches!(
            &unwritten,
            Sweep::Polled { cursor: Remembered::Failed(Stop::Store(reason)), .. }
                if reason == "the store could not be reached: broken"
        ),
        "{unwritten:?}"
    );
    let raced = swept(
        &config(""),
        &faulty(Fault::CursorConflicts),
        &Script::answering(&answers),
    );
    assert!(
        matches!(
            &raced,
            Sweep::Polled { cursor: Remembered::Failed(Stop::Store(reason)), .. }
                if reason == "another run moved the source's cursor first"
        ),
        "{raced:?}"
    );
}

#[test]
fn a_source_that_cannot_be_read_or_reached_stops_its_poll() {
    let config = config("");
    let source = |reason: &str| Sweep::Stopped(Stop::Source(reason.to_owned()));
    assert_eq!(
        swept(&config, &faulty(Fault::Cursors), &Script::default()),
        Sweep::Stopped(Stop::Store(
            "the store could not be reached: broken".to_owned()
        ))
    );
    assert!(matches!(
        swept(&config, &healthy(), &Script::default()),
        Sweep::Stopped(Stop::Unreachable(_))
    ));
    let body = releases(&["v1"]);
    assert!(matches!(
        swept(
            &config,
            &healthy(),
            &Script::answering(&[(RELEASES, 200, &body)])
        ),
        Sweep::Stopped(Stop::Unreachable(_))
    ));
    assert_eq!(
        swept(
            &config,
            &healthy(),
            &Script::answering(&[(RELEASES, 200, &body), (REPOSITORY.0, 404, "{}")])
        ),
        Sweep::Stopped(Stop::Denied(
            404,
            "GitHub's repository was answered with 404; check the names and ids the config gives"
                .to_owned()
        ))
    );
    assert_eq!(
        swept(
            &config,
            &healthy(),
            &Script::answering(&[(RELEASES, 500, "{}"), REPOSITORY])
        ),
        source("GitHub's releases was answered with 500")
    );
}

#[test]
fn a_source_waiting_for_its_repository_reads_it_not_found_as_nothing_yet() {
    let store = healthy();
    let mut config = config("");
    forged(&mut config, |options| {
        options.missing = Some(herald_core::Missing::Wait);
    });
    let body = releases(&["v1"]);
    assert_eq!(
        swept(
            &config,
            &store,
            &Script::answering(&[(RELEASES, 200, &body), (REPOSITORY.0, 404, "{}")])
        ),
        Sweep::Missing("GitHub's repository was not found".to_owned())
    );
    assert!(cursor(&store).is_none());
    assert_eq!(
        swept(
            &config,
            &store,
            &Script::answering(&[(RELEASES, 500, "{}"), REPOSITORY, REPOSITORY])
        ),
        Sweep::Stopped(Stop::Source(
            "GitHub's releases was answered with 500".to_owned()
        ))
    );
}

#[test]
fn doctor_online_notes_the_repository_a_waiting_source_finds_not_found() {
    let mut config = config("");
    forged(&mut config, |options| {
        options.missing = Some(herald_core::Missing::Wait);
    });
    let script = Script::keyed(std::collections::BTreeMap::from([(
        format!("https://api.github.com{}", REPOSITORY.0),
        lunarlight_http::Response::new(404, Headers::new(), b"{}".to_vec()),
    )]));
    let prepared =
        pollster::block_on(prepare(&config, &secrets(), &FakeMacs, Uses::Polls)).unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let findings = pollster::block_on(herald_flows::online(
        &connected,
        (&FakeMacs, NOON),
        (
            &herald_ports::Unstreamed,
            &herald_testing::FakeClock::at(NOON),
            None,
        ),
        None,
    ));
    assert!(
        findings.notes.contains(
            &"The source gate: GitHub's repository was not found; each poll reads it again until it is found, as missing = \"wait\" says."
                .to_owned()
        ),
        "{:?}",
        findings.notes
    );
}

#[test]
fn a_source_token_is_resolved_with_the_rest_of_the_config() {
    let mut config = config("");
    forged(&mut config, |options| {
        options.token = Some(herald_core::SecretRef {
            secret: "GITHUB_TOKEN".to_owned(),
        });
    });
    assert_eq!(
        pollster::block_on(prepare(&config, &secrets(), &FakeMacs, Uses::Polls)).err(),
        Some(PrepareError::Unread(vec![UnreadSecret {
            error: SecretError::Missing {
                name: "GITHUB_TOKEN".to_owned()
            },
            keys: Vec::new(),
        }]))
    );
    assert!(pollster::block_on(prepare(&config, &secrets(), &FakeMacs, Uses::Announces)).is_ok());
    let tokened = secrets().with("GITHUB_TOKEN", "github-token");
    assert!(pollster::block_on(prepare(&config, &tokened, &FakeMacs, Uses::Polls)).is_ok());
}

#[test]
fn a_command_reads_its_sources_secrets_alone_or_none_beside_its_store_s() {
    let mut config = config("");
    forged(&mut config, |options| {
        options.token = Some(herald_core::SecretRef {
            secret: "GITHUB_TOKEN".to_owned(),
        });
    });
    let none = herald_testing::FakeSecrets::default();
    let prepared = |secrets: &herald_testing::FakeSecrets, uses: Uses| {
        pollster::block_on(prepare(&config, secrets, &FakeMacs, uses))
    };
    assert!(prepared(&none, Uses::Keeps).is_ok());
    let tokened = herald_testing::FakeSecrets::default().with("GITHUB_TOKEN", "github-token");
    assert!(prepared(&tokened, Uses::Reads).is_ok());
    let unread = |secrets: &herald_testing::FakeSecrets, uses: Uses| match prepared(secrets, uses) {
        Err(PrepareError::Unread(unread)) => unread
            .into_iter()
            .map(|unread| unread.error)
            .collect::<Vec<_>>(),
        other => panic!("{uses:?} prepared as {other:?}"),
    };
    let missing = |name: &str| SecretError::Missing {
        name: name.to_owned(),
    };
    assert_eq!(unread(&none, Uses::Reads), [missing("GITHUB_TOKEN")]);
    assert_eq!(
        unread(&tokened, Uses::Announces),
        [missing("HERALD_DISCORD_TOKEN")]
    );
    assert_eq!(
        unread(&none, Uses::Polls),
        [missing("GITHUB_TOKEN"), missing("HERALD_DISCORD_TOKEN")]
    );
}

#[test]
fn a_registry_is_polled_as_a_forge_is_with_one_request() {
    let store = healthy();
    let mut config = config("");
    config.sources.insert(
        SourceName::new("gate"),
        Source::new(RegistrySource {
            registry: Registry::CratesIo,
            options: RegistryOptions {
                package: Some("gate".to_owned()),
                backfill: 1,
                ..RegistryOptions::default()
            },
            fitted: None,
        }),
    );
    let versions = serde_json::json!({ "versions": [
        { "num": "0.2.0", "created_at": "2026-10-31T12:00:00Z", "yanked": false },
        { "num": "0.1.0", "created_at": "2026-10-30T12:00:00Z", "yanked": false },
    ]})
    .to_string();
    let mut answers = vec![(VERSIONS, 200, versions.as_str())];
    answers.extend(announced());
    let Sweep::Polled {
        first,
        found,
        announced,
        cursor: remembered,
        ..
    } = swept(
        &config,
        &store,
        &Script::answering(&answers).headed(&[("ETag", "\"v1\"")]),
    )
    else {
        panic!("the registry was not polled");
    };
    assert_eq!((first, found, remembered), (true, 2, Remembered::Advanced));
    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].event.version(), Some("0.2.0"));
    let unchanged = Script::answering(&[(VERSIONS, 304, "")]);
    assert_eq!(swept(&config, &store, &unchanged), Sweep::Unchanged);
    let refused = Script::answering(&[(VERSIONS, 404, "{}")]);
    assert_eq!(
        swept(&config, &store, &refused),
        Sweep::Stopped(Stop::Denied(
            404,
            "crates.io's versions was answered with 404; check the names and ids the config gives"
                .to_owned()
        ))
    );
}

#[test]
fn a_registry_source_that_waits_marks_a_missing_package_and_announces_its_first_versions() {
    let store = healthy();
    let mut config = config("");
    config.sources.insert(
        SourceName::new("gate"),
        Source::new(RegistrySource {
            registry: Registry::CratesIo,
            options: RegistryOptions {
                package: Some("gate".to_owned()),
                unpublished: Some(herald_sources_registry::Unpublished::Wait),
                ..RegistryOptions::default()
            },
            fitted: None,
        }),
    );
    let missing = Script::answering(&[(VERSIONS, 404, "{}")]);
    assert_eq!(
        swept(&config, &store, &missing),
        Sweep::Unpublished {
            until: NOON
                .checked_add(jiff::SignedDuration::from_hours(30 * 24))
                .unwrap(),
            cursor: Remembered::Advanced,
        }
    );
    let waiting = cursor(&store).unwrap();
    assert_eq!((waiting.unpublished, waiting.seen.len()), (Some(NOON), 0));
    let versions = serde_json::json!({ "versions": [
        { "num": "0.2.0", "created_at": "2026-10-31T12:00:00Z", "yanked": false },
        { "num": "0.1.0", "created_at": "2026-10-30T12:00:00Z", "yanked": false },
    ]})
    .to_string();
    let mut answers = vec![(VERSIONS, 200, versions.as_str())];
    answers.extend(announced());
    answers.extend(announced().into_iter().filter(|answer| *answer != WHO));
    let Sweep::Polled {
        first, announced, ..
    } = swept(&config, &store, &Script::answering(&answers))
    else {
        panic!("the published package was not polled");
    };
    assert!(!first);
    assert_eq!(announced.len(), 2);
    assert_eq!(cursor(&store).unwrap().unpublished, None);
}

#[test]
fn a_docker_hub_token_is_exchanged_before_each_poll_and_a_refused_exchange_stops_it() {
    let store = healthy();
    let mut config = config("");
    config.sources.insert(
        SourceName::new("gate"),
        Source::new(RegistrySource {
            registry: Registry::DockerHub,
            options: RegistryOptions {
                package: Some("nightworksio/gate".to_owned()),
                token: Some(herald_core::SecretRef {
                    secret: "HERALD_DOCKER_HUB_TOKEN".to_owned(),
                }),
                username: Some("wessel".to_owned()),
                backfill: 1,
                ..RegistryOptions::default()
            },
            fitted: None,
        }),
    );
    let secrets = secrets().with("HERALD_DOCKER_HUB_TOKEN", "dckr_pat_1");
    let tags = serde_json::json!({ "results": [
        { "name": "0.2.0", "tag_last_pushed": "2026-10-31T12:00:00Z" },
    ]})
    .to_string();
    let exchanged = (
        "POST https://hub.docker.com/v2/auth/token",
        200,
        r#"{"access_token":"jwt-1"}"#,
    );
    let mut answers = vec![
        exchanged,
        (
            "/repositories/gate/tags?page_size=30&ordering=last_updated",
            200,
            tags.as_str(),
        ),
    ];
    answers.extend(announced());
    let script = Script::answering(&answers);
    let Sweep::Polled { found, .. } = swept_with(&config, &store, &script, &secrets) else {
        panic!("Docker Hub was not polled");
    };
    assert_eq!(found, 1);
    let sent: serde_json::Value = serde_json::from_slice(&script.bodies()[0]).unwrap();
    assert_eq!(
        sent,
        serde_json::json!({ "identifier": "wessel", "secret": "dckr_pat_1" })
    );
    let refused = Script::answering(&[(exchanged.0, 401, r#"{"detail":"no"}"#)]);
    let Sweep::Stopped(Stop::Denied(401, reason)) =
        swept_with(&config, &healthy(), &refused, &secrets)
    else {
        panic!("a refused exchange did not stop the poll for good");
    };
    assert!(reason.contains("check the username"), "{reason}");
    assert_eq!(refused.seen().len(), 1);
}

#[test]
fn a_feed_is_polled_with_one_request_and_its_entries_announced() {
    let store = healthy();
    let mut config = config("");
    config.sources.insert(
        SourceName::new("gate"),
        Source::new(FeedOptions {
            url: "https://blog.example/feed.xml".into(),
            backfill: 1,
            ..FeedOptions::default()
        }),
    );
    let feed = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>Blog</title>\
        <entry><id>2</id><title>Second</title><updated>2026-10-31T12:00:00Z</updated></entry>\
        <entry><id>1</id><title>First</title><updated>2026-10-30T12:00:00Z</updated></entry></feed>";
    let mut answers = vec![(FEED, 200, feed)];
    answers.extend(announced());
    let Sweep::Polled {
        first,
        found,
        announced,
        ..
    } = swept(&config, &store, &Script::answering(&answers))
    else {
        panic!("the feed was not polled");
    };
    assert_eq!((first, found), (true, 2));
    assert_eq!(announced[0].event.title(), "Second");
    let unchanged = Script::answering(&[(FEED, 304, "")]);
    assert_eq!(swept(&config, &store, &unchanged), Sweep::Unchanged);
}

#[test]
fn a_feed_s_cursor_holding_entries_by_its_url_announces_none_of_them_again_and_holds_them_by_digest()
 {
    let store = healthy();
    let mut config = config("");
    config.sources.insert(
        SourceName::new("gate"),
        Source::new(FeedOptions {
            url: FEED.into(),
            ..FeedOptions::default()
        }),
    );
    let before = Cursor {
        seen: vec![
            Identity::new(format!("{FEED}#2")),
            Identity::new(format!("{FEED}#1")),
        ],
        ..Cursor::default()
    };
    pollster::block_on(
        store
            .inner
            .put_cursor(&SourceName::new("gate"), &before, None),
    )
    .unwrap();
    let feed = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title>Blog</title>\
        <entry><id>2</id><title>Second</title><updated>2026-10-31T12:00:00Z</updated></entry>\
        <entry><id>1</id><title>First</title><updated>2026-10-30T12:00:00Z</updated></entry></feed>";
    let Sweep::Polled {
        first, announced, ..
    } = swept(&config, &store, &Script::answering(&[(FEED, 200, feed)]))
    else {
        panic!("the feed was not polled");
    };
    assert!(!first);
    assert_eq!(announced, Vec::new());
    let named = format!("blog.example/feed/{}", herald_core::digest(FEED));
    assert_eq!(
        cursor(&store).unwrap().seen,
        [
            Identity::new(format!("{named}#2")),
            Identity::new(format!("{named}#1")),
        ]
    );
}

#[test]
fn a_poll_reads_as_many_as_the_source_s_page_and_remembers_as_many_as_it_says() {
    let store = healthy();
    let mut config = config("");
    forged(&mut config, |options| {
        options.page = std::num::NonZeroUsize::new(2);
        options.remembered = std::num::NonZeroUsize::new(2);
    });
    let three = releases(&["v3", "v2", "v1"]);
    let paged = "/repos/nightworksio/php-mutation-gate/releases?per_page=2";
    let first = Script::answering(&[(paged, 200, &three), REPOSITORY]);
    assert!(matches!(
        swept(&config, &store, &first),
        Sweep::Polled { found: 3, .. }
    ));
    assert_eq!(cursor(&store).unwrap().seen, seen(&["v3", "v2"]));
    forged(&mut config, |options| {
        options.parse = Some(herald_core::Size(three.len() - 1));
    });
    let large = Script::answering(&[(paged, 200, &three), REPOSITORY]);
    let Sweep::Stopped(Stop::Source(reason)) = swept(&config, &healthy(), &large) else {
        panic!("a releases answer past parse was read");
    };
    assert!(
        reason.contains(&format!("larger than the {} bytes", three.len() - 1)),
        "{reason}"
    );
}

#[test]
fn a_poll_near_its_host_s_time_limit_asks_no_source_and_keeps_its_cursor() {
    let store = healthy();
    let script = Script::default();
    let budget = herald_flows::Budget {
        until: Some(NOON),
        ..herald_flows::Budget::UNBOUNDED
    };
    assert_eq!(
        swept_within(&config(""), &store, &script, &secrets(), budget),
        Sweep::Stopped(Stop::Limit(
            "0s was left of the run's time, no more than the 0s a send needs, so the next run sends the rest"
                .to_owned()
        ))
    );
    assert_eq!(script.seen(), Vec::<String>::new());
    assert_eq!(cursor(&store), None);
}

mod announced;
mod deadline;
mod issues;
mod origin;
mod signals;
