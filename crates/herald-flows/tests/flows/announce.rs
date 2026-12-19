use std::sync::atomic::{AtomicUsize, Ordering};

use herald_config::{Config, Uses, load};
use herald_core::{Chore, Entry, Identity, Key, RouteId, SourceName, Step};
use herald_flows::{
    Announced, Budget, Outcome, Ports, PrepareError, Requests, Stop, announce, prepare,
};
use herald_ports::{Announcements, Base, Ledger, Pins, Schedules};
use herald_testing::{FakeClock, FakeSecrets, FakeSigner};
use jiff::SignedDuration;
use lunarlight_http::{Http, HttpError, Request, Response};

use crate::harness::*;

mod found;

#[test]
fn an_event_is_announced_once_and_a_rerun_sends_nothing() {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]);
    let config = config("");
    let first = pollster::block_on(run(&config, &store, &clock, &script, "v1", "r1"));
    assert_eq!(first[0].route, RouteId::new("releases"));
    assert_eq!(outcome(&first), &Outcome::Sent { steps: all() });
    let key = Key::derive(&RouteId::new("releases"), &Identity::new("github.com/1/v1"));
    let entry = pollster::block_on(store.entry(&key))
        .unwrap()
        .unwrap()
        .value;
    assert_eq!(entry.lease, None);
    let schedules = pollster::block_on(store.every_schedule()).unwrap();
    assert_eq!(schedules.len(), 1);
    assert_eq!(schedules[0].chore, Chore::Archive);
    assert_eq!(schedules[0].thread, "7");
    let again = pollster::block_on(run(&config, &store, &clock, &script, "v1", "r2"));
    assert_eq!(outcome(&again), &Outcome::AlreadyAnnounced);
    assert_eq!(script.seen().len(), 6);
    assert!(
        script.seen()[0]
            .starts_with("POST https://discord.com/api/v10/channels/1566200000000000100/messages")
    );
}

#[test]
fn an_event_no_route_takes_is_announced_nowhere() {
    let store = healthy();
    let config = config("");
    let prepared =
        pollster::block_on(prepare(&config, &secrets(), &FakeSigner, Uses::Polls)).unwrap();
    let connected = prepared
        .connect(|_| Ok::<_, ()>(Script::default()))
        .unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store: &store,
        clock: &FakeClock::at(NOON),
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    let announced = pollster::block_on(announce(
        &config,
        &connected,
        &ports,
        &SourceName::new("elsewhere"),
        &event("v1"),
        "r1",
    ));
    assert_eq!(announced, []);
}

#[test]
fn a_run_held_by_another_sends_nothing() {
    let store = healthy();
    let key = Key::derive(&RouteId::new("releases"), &Identity::new("github.com/1/v1"));
    let until = NOON.checked_add(SignedDuration::from_mins(5)).unwrap();
    pollster::block_on(store.put_entry(&Entry::new(key).claimed_by("other", NOON, until), None))
        .unwrap();
    let script = Script::default();
    let held = pollster::block_on(run(
        &config(""),
        &store,
        &FakeClock::at(NOON),
        &script,
        "v1",
        "r1",
    ));
    assert_eq!(
        outcome(&held),
        &Outcome::Held {
            by: "other".to_owned(),
            until
        }
    );
    assert_eq!(script.seen(), Vec::<String>::new());
}

#[test]
fn a_run_stopped_by_a_rate_limit_is_finished_by_the_next_after_it_asks_what_landed() {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let config = config("");
    let limited = Script::answering(&[
        POSTED,
        (
            "/channels/1566200000000000100/messages/1/crosspost",
            429,
            r#"{"retry_after":2.5}"#,
        ),
    ]);
    let first = pollster::block_on(run(&config, &store, &clock, &limited, "v1", "r1"));
    assert_eq!(
        outcome(&first),
        &Outcome::Stopped {
            landed: vec![Step::Post],
            remaining: all()[1..].to_vec(),
            reason: Stop::RetryAfter(SignedDuration::from_millis(2500)),
        }
    );
    let readback = r#"[{"id":"1","type":0,"author":{"id":"99"},"flags":1,"embeds":[{"url":"https://example.org/r#herald-ROUTE.MARK"}]}]"#;
    let marked = readback.replace("ROUTE.MARK", &marks());
    let finishing = Script::answering(&[
        WHO,
        (
            "/channels/1566200000000000100/messages?limit=100",
            200,
            &marked,
        ),
        THREADED,
        PINNED,
        NO_PINS,
    ]);
    let second = pollster::block_on(run(&config, &store, &clock, &finishing, "v1", "r2"));
    assert_eq!(
        outcome(&second),
        &Outcome::Sent {
            steps: all()[1..].to_vec()
        }
    );
}

#[derive(Clone)]
struct Tallied<'a> {
    script: Script,
    made: &'a AtomicUsize,
}

impl Http for Tallied<'_> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.made.fetch_add(1, Ordering::Relaxed);
        self.script.send(request).await
    }
}

#[test]
fn a_run_near_its_host_s_request_limit_starts_no_send_and_the_next_sends_the_rest_without_asking_what_landed()
 {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let config = config("");
    let made = AtomicUsize::new(5);
    let budget = Budget {
        requests: Some(Requests {
            made: &made,
            from: 5,
            most: 3,
            spare: 1,
        }),
        ..Budget::UNBOUNDED
    };
    let tallied = Tallied {
        script: Script::answering(&[POSTED, CROSSPOSTED, THREADED]),
        made: &made,
    };
    let first = pollster::block_on(run_within(
        &config,
        &store,
        (&clock, budget),
        &tallied,
        "v1",
        "r1",
    ));
    assert_eq!(
        outcome(&first),
        &Outcome::Stopped {
            landed: all()[..2].to_vec(),
            remaining: all()[2..].to_vec(),
            reason: Stop::Limit(
                "2 of the 3 outbound requests the host allows were made, so the next run sends the rest"
                    .to_owned()
            ),
        }
    );
    let rest = Script::answering(&[THREADED, PINNED, WHO, NO_PINS]);
    let second = pollster::block_on(run(&config, &store, &clock, &rest, "v1", "r2"));
    assert_eq!(
        outcome(&second),
        &Outcome::Sent {
            steps: all()[2..].to_vec()
        }
    );
    assert!(
        rest.seen().iter().all(|seen| !seen.contains("limit=100")),
        "{:?}",
        rest.seen()
    );
}

#[test]
fn a_run_near_its_host_s_time_limit_starts_no_send() {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let script = Script::default();
    let budget = Budget {
        until: NOON.checked_add(SignedDuration::from_secs(10)).ok(),
        spare: SignedDuration::from_secs(10),
        requests: None,
    };
    let first = pollster::block_on(run_within(
        &config(""),
        &store,
        (&clock, budget),
        &script,
        "v1",
        "r1",
    ));
    assert_eq!(
        outcome(&first),
        &Outcome::Stopped {
            landed: Vec::new(),
            remaining: all(),
            reason: Stop::Limit(
                "10s was left of the run's time, no more than the 10s a send needs, so the next run sends the rest"
                    .to_owned()
            ),
        }
    );
    assert_eq!(script.seen(), Vec::<String>::new());
}

#[test]
fn a_refusal_or_an_unreachable_destination_stops_the_run() {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let config = config("");
    let refused = Script::answering(&[(
        "/channels/1566200000000000100/messages",
        403,
        r#"{"code":50013,"message":"Missing Permissions"}"#,
    )]);
    let first = pollster::block_on(run(&config, &store, &clock, &refused, "v1", "r1"));
    assert_eq!(
        outcome(&first),
        &Outcome::Stopped {
            landed: Vec::new(),
            remaining: all(),
            reason: Stop::Refused(
                "Discord refused it with 403: 50013 Missing Permissions: herald cannot post each announcement without Send Messages in the channel; herald doctor --online names each permission the route lacks; check what herald's credential is allowed to do there".to_owned()
            ),
        }
    );
    let silent = Script::default();
    let second = pollster::block_on(run(&config, &store, &clock, &silent, "v2", "r1"));
    assert!(matches!(
        outcome(&second),
        Outcome::Stopped { reason: Stop::Unreachable(reason), .. } if reason.contains(herald_testing::UNSCRIPTED)
    ));
}

#[test]
fn a_route_pinning_by_store_unpins_the_pin_the_store_remembers_and_remembers_its_own() {
    let store = healthy();
    pollster::block_on(store.put_pinned(&RouteId::new("releases"), "0")).unwrap();
    let config = pinned_by_store(config(""));
    let script = Script::answering(&[
        POSTED,
        CROSSPOSTED,
        THREADED,
        PINNED,
        ("/channels/1566200000000000100/messages/pins/0", 204, ""),
    ]);
    let announced = pollster::block_on(run(
        &config,
        &store,
        &FakeClock::at(NOON),
        &script,
        "v1",
        "r1",
    ));
    assert_eq!(outcome(&announced), &Outcome::Sent { steps: all() });
    assert_eq!(
        pollster::block_on(store.pinned(&RouteId::new("releases"))).unwrap(),
        Some("1".to_owned())
    );
}

#[test]
fn a_route_pinning_by_store_that_stops_before_it_unpins_remembers_the_pin_it_found() {
    let store = healthy();
    pollster::block_on(store.put_pinned(&RouteId::new("releases"), "0")).unwrap();
    let config = pinned_by_store(config(""));
    let script = Script::answering(&[
        POSTED,
        (
            "/channels/1566200000000000100/messages/1/crosspost",
            403,
            r#"{"code":50013,"message":"Missing Permissions"}"#,
        ),
    ]);
    let stopped = pollster::block_on(run(
        &config,
        &store,
        &FakeClock::at(NOON),
        &script,
        "v1",
        "r1",
    ));
    assert!(matches!(outcome(&stopped), Outcome::Stopped { .. }));
    assert_eq!(
        pollster::block_on(store.pinned(&RouteId::new("releases"))).unwrap(),
        Some("0".to_owned())
    );
}

fn pinned_by_store(mut config: Config) -> Config {
    config.routes[0].route.delivery.pin = Some(herald_core::Pinning::Store);
    config
}

fn token_named(name: &str) -> Config {
    let mut config = config("");
    if let Some(destination) = config.destinations.values_mut().next()
        && let Some(mut options) = destination
            .of::<herald_dest_discord::DestinationOptions>()
            .cloned()
    {
        options.token = Some(herald_core::SecretRef {
            secret: name.to_owned(),
        });
        *destination = herald_config::Destination::new(options);
    }
    config
}

#[test]
fn an_event_a_template_cannot_render_or_a_marker_key_that_fails_stops_before_anything_is_sent() {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let script = Script::default();
    let rendered = pollster::block_on(run(&config(""), &store, &clock, &script, "boom", "r1"));
    assert!(matches!(
        outcome(&rendered),
        Outcome::Stopped {
            reason: Stop::Template(_),
            ..
        }
    ));
    let mut keyed = config("");
    keyed.marker_key = Some(herald_core::SecretRef {
        secret: "BAD".to_owned(),
    });
    let secrets = secrets().with("BAD", "x");
    let prepared = pollster::block_on(prepare(&keyed, &secrets, &FakeSigner, Uses::Polls)).unwrap();
    assert_eq!(prepared.derived(), Vec::<&RouteId>::new());
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store: &store,
        clock: &clock,
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    let marked = pollster::block_on(announce(
        &keyed,
        &connected,
        &ports,
        &SourceName::new("gate"),
        &event("v1"),
        "r1",
    ));
    assert!(matches!(
        outcome(&marked),
        Outcome::Stopped {
            reason: Stop::Marker(_),
            ..
        }
    ));
    assert_eq!(script.seen(), Vec::<String>::new());
}

#[test]
fn credentials_and_marker_keys_that_cannot_be_resolved_say_why() {
    let loaded = config("");
    let missing = pollster::block_on(prepare(
        &loaded,
        &FakeSecrets::default(),
        &FakeSigner,
        Uses::Polls,
    ))
    .unwrap_err();
    assert!(
        missing.to_string().contains("HERALD_DISCORD_TOKEN"),
        "{missing}"
    );
    let underived = pollster::block_on(prepare(
        &loaded,
        &FakeSecrets::default()
            .with("HERALD_DISCORD_TOKEN", "x")
            .with("BAD", "y"),
        &FakeSigner,
        Uses::Polls,
    ));
    assert!(underived.is_ok());
    let mut bad = token_named("BAD");
    let derived = pollster::block_on(prepare(
        &bad,
        &FakeSecrets::default().with("BAD", "y"),
        &FakeSigner,
        Uses::Polls,
    ))
    .unwrap_err();
    assert!(matches!(derived, PrepareError::Crypto(_)), "{derived}");
    assert!(derived.to_string().contains("BAD"), "{derived}");
    if let Some(destination) = bad.destinations.values_mut().next()
        && let Some(mut options) = destination
            .of::<herald_dest_discord::DestinationOptions>()
            .cloned()
    {
        options.token = None;
        *destination = herald_config::Destination::new(options);
    }
    let none = pollster::block_on(prepare(&bad, &secrets(), &FakeSigner, Uses::Polls)).unwrap_err();
    assert_eq!(
        none.to_string(),
        "the destination \"discord\" names no credential; give it the token or webhook it reaches its platform with, as [destinations.discord] token = { secret = \"NAME\" }"
    );
    let mut orphan = config("");
    orphan.destinations.clear();
    let lost =
        pollster::block_on(prepare(&orphan, &secrets(), &FakeSigner, Uses::Polls)).unwrap_err();
    let unplaced = "the route \"releases\" names a destination the config does not have, or one of another kind; run herald doctor and fix what it names";
    assert_eq!(lost.to_string(), unplaced);
    let mut crossed = config("");
    for destination in crossed.destinations.values_mut() {
        if let Some(options) = destination.of::<herald_dest_discord::DestinationOptions>() {
            *destination =
                herald_config::Destination::new(herald_dest_fediverse::DestinationOptions {
                    server: "https://mastodon.example".to_owned(),
                    token: options.token.clone().unwrap(),
                    read_back: None,
                    symbols: None,
                    waits: None,
                });
        }
    }
    let crossed =
        pollster::block_on(prepare(&crossed, &secrets(), &FakeSigner, Uses::Polls)).unwrap_err();
    assert_eq!(crossed.to_string(), unplaced);
    let prepared =
        pollster::block_on(prepare(&loaded, &secrets(), &FakeSigner, Uses::Polls)).unwrap();
    assert_eq!(prepared.derived(), [&RouteId::new("releases")]);
    assert_eq!(
        prepared
            .connect(|_| Err::<Script, _>("no client"))
            .unwrap_err(),
        "no client"
    );
}

#[test]
fn a_run_stepping_merge_queues_reads_no_destination_s_credential_and_prepares_no_route() {
    let prepared = pollster::block_on(prepare(
        &config(""),
        &FakeSecrets::default(),
        &FakeSigner,
        Uses::Merges,
    ))
    .unwrap();
    assert_eq!(prepared.derived(), Vec::<&RouteId>::new());
}

#[test]
fn a_post_an_earlier_run_attempted_and_the_channel_does_not_show_is_sent_again() {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let config = config("");
    let unreachable = Script::default();
    let first = pollster::block_on(run(&config, &store, &clock, &unreachable, "v1", "r1"));
    assert!(matches!(
        outcome(&first),
        Outcome::Stopped {
            reason: Stop::Unreachable(_),
            ..
        }
    ));
    let resending = Script::answering(&[
        WHO,
        (
            "/channels/1566200000000000100/messages?limit=100",
            200,
            "[]",
        ),
        POSTED,
        CROSSPOSTED,
        THREADED,
        PINNED,
        NO_PINS,
    ]);
    let second = pollster::block_on(run(&config, &store, &clock, &resending, "v1", "r2"));
    assert_eq!(outcome(&second), &Outcome::Sent { steps: all() });
}

#[test]
fn a_post_an_earlier_run_attempted_is_not_sent_again_while_the_channel_cannot_be_read() {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let config = config("");
    pollster::block_on(run(&config, &store, &clock, &Script::default(), "v1", "r1"));
    let reason = |script: &Script, run_name: &str| {
        let announced = pollster::block_on(run(&config, &store, &clock, script, "v1", run_name));
        let Outcome::Stopped { landed, reason, .. } = outcome(&announced).clone() else {
            panic!("the route was not stopped");
        };
        assert_eq!(landed, Vec::<Step>::new());
        assert!(script.answers.lock().unwrap().is_empty());
        reason
    };
    let limited = Script::answering(&[("/users/@me", 429, r#"{"retry_after":2}"#)]);
    assert_eq!(
        reason(&limited, "r2"),
        Stop::RetryAfter(SignedDuration::from_secs(2))
    );
    let forbidden = Script::answering(&[
        WHO,
        (
            "/channels/1566200000000000100/messages?limit=100",
            403,
            r#"{"code":50001,"message":"Missing Access"}"#,
        ),
    ]);
    assert_eq!(
        reason(&forbidden, "r3"),
        Stop::Unread(
            "the destination's posts could not be read: Discord refused it with 403: 50001 Missing Access; check what herald's credential is allowed to do there"
                .to_owned()
        )
    );
}

/// What announcing `v1` from `gate` as `config` routes it does, through a
/// Discord webhook named `HOOK`, and the script that answered it.
fn hooked(config: &Config, store: &Failing) -> (Vec<Announced>, Script) {
    let prepared = pollster::block_on(prepare(
        config,
        &FakeSecrets::default().with("HOOK", "https://discord.com/api/webhooks/1/x"),
        &FakeSigner,
        Uses::Polls,
    ))
    .unwrap();
    let script = Script::answering(&[(
        "[REDACTED:HOOK]?wait=true&with_components=true",
        200,
        r#"{"id":"5","channel_id":"6"}"#,
    )]);
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store,
        clock: &FakeClock::at(NOON),
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    let announced = pollster::block_on(announce(
        config,
        &connected,
        &ports,
        &SourceName::new("gate"),
        &event("v1"),
        "r1",
    ));
    (announced, script)
}

#[test]
fn a_webhook_destination_posts_and_opens_no_thread_to_keep() {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.hook]
kind = "discord"
webhook = { secret = "HOOK" }
[sources.gate]
kind = "github"
repository = "o/r"
[[routes]]
id = "hooked"
sources = ["gate"]
destination = "hook"
template = "t"
[templates.t]
title = "{{ event.title }}"
body = "{{ event.body }}"
"#;
    let config = load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let store = healthy();
    let (announced, _) = hooked(&config, &store);
    assert_eq!(
        outcome(&announced),
        &Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    assert_eq!(
        pollster::block_on(store.every_schedule()).unwrap(),
        Vec::new()
    );
}

#[test]
fn a_webhook_posting_into_a_forum_keeps_no_thread_even_when_its_route_asks() {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.hook]
kind = "discord"
webhook = { secret = "HOOK" }
[sources.gate]
kind = "github"
repository = "o/r"
[[routes]]
id = "hooked"
sources = ["gate"]
destination = "hook"
template = "t"
forum = true
thread = { name = "{{ event.attributes.version }}" }
[templates.t]
title = "{{ event.title }}"
body = "{{ event.body }}"
"#;
    let mut config = load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    if let Some(thread) = config.routes[0].route.delivery.thread.as_mut() {
        thread.archive_after = Some(SignedDuration::from_hours(24));
    }
    let store = healthy();
    let (announced, _) = hooked(&config, &store);
    assert_eq!(
        outcome(&announced),
        &Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    assert_eq!(
        pollster::block_on(store.every_schedule()).unwrap(),
        Vec::new()
    );
}

#[test]
fn a_post_writes_the_symbols_its_destination_sets_where_its_markup_has_none() {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.hook]
kind = "discord"
webhook = { secret = "HOOK" }
symbols = { done = "✓" }
[sources.gate]
kind = "github"
repository = "o/r"
[[routes]]
id = "hooked"
sources = ["gate"]
destination = "hook"
template = "t"
[templates.t]
title = "{{ event.title }}"
body = "- [x] {{ event.attributes.version }}"
"#;
    let config = crate::harness::loaded(text);
    let (announced, script) = hooked(&config, &healthy());
    assert_eq!(
        outcome(&announced),
        &Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    let posted = String::from_utf8(script.bodies().concat()).unwrap();
    assert!(posted.contains("✓ v1"), "{posted}");
}

#[test]
fn routes_and_sources_on_one_base_share_its_http() {
    let config = config(
        "[[routes]]\nid = \"second\"\nsources = [\"gate\"]\ndestination = \"discord\"\nchannel = \"1566200000000000200\"\ntemplate = \"release\"\n[sources.cli]\nkind = \"github\"\nrepository = \"cli/cli\"\n",
    );
    let prepared =
        pollster::block_on(prepare(&config, &secrets(), &FakeSigner, Uses::Polls)).unwrap();
    let mut made = Vec::new();
    let connected = prepared.connect(|base| {
        made.push(format!("{base:?}"));
        Ok::<_, ()>(Script::default())
    });
    assert!(connected.is_ok());
    assert_eq!(
        made,
        [
            format!("{:?}", Base::At("https://discord.com/api/v10")),
            format!("{:?}", Base::At("https://api.github.com"))
        ]
    );
    let refused = pollster::block_on(prepare(&config, &secrets(), &FakeSigner, Uses::Polls))
        .unwrap()
        .connect(|base| match base {
            Base::At(url) if url.contains("github") => Err(url.to_owned()),
            _ => Ok(Script::default()),
        });
    assert_eq!(refused.err().as_deref(), Some("https://api.github.com"));
}

fn failing(fault: Fault) -> Outcome {
    let store = Failing { fault, ..healthy() };
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED]);
    let config = pinned_by_store(config(""));
    let announced = pollster::block_on(run(
        &config,
        &store,
        &FakeClock::at(NOON),
        &script,
        "v1",
        "r1",
    ));
    announced[0].outcome.clone()
}

#[test]
fn a_store_that_fails_or_is_written_by_another_run_stops_the_run_and_says_where() {
    let reason = |outcome: Outcome| match outcome {
        Outcome::Stopped {
            reason: Stop::Store(reason),
            ..
        } => reason,
        other => panic!("{other:?}"),
    };
    for fault in [
        Fault::Reads,
        Fault::ReadsOnce,
        Fault::Claims,
        Fault::Schedules,
        Fault::Pins,
        Fault::RemembersPins,
        Fault::Releases,
    ] {
        assert_eq!(
            reason(failing(fault)),
            "the store could not be reached: broken",
            "{fault:?}"
        );
    }
    assert_eq!(
        reason(failing(Fault::ClaimConflicts)),
        "another run claimed the announcement first"
    );
    assert_eq!(
        reason(failing(Fault::Writes)),
        "another run wrote the announcement's ledger entry first"
    );
}

fn latest_after(store: &Failing) -> Option<herald_core::Latest> {
    pollster::block_on(store.latest("php-mutation-gate"))
        .unwrap()
        .map(|kept| kept.value)
}

fn announced_by(store: &Failing) -> Outcome {
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]);
    let announced = pollster::block_on(run(
        &config(""),
        store,
        &FakeClock::at(NOON),
        &script,
        "v1",
        "r1",
    ));
    announced[0].outcome.clone()
}

#[test]
fn an_announced_event_is_kept_as_what_its_project_last_announced_on_its_route() {
    let store = healthy();
    assert_eq!(announced_by(&store), Outcome::Sent { steps: all() });
    let latest = latest_after(&store).unwrap();
    assert_eq!(latest.newest, herald_core::Shown::of(&event("v1")));
    assert_eq!(latest.stable, Some(latest.newest.clone()));
    assert_eq!(
        latest.routes,
        std::collections::BTreeSet::from([RouteId::new("releases")])
    );
}

#[test]
fn what_cannot_be_kept_stops_a_sent_run_and_the_next_run_keeps_it() {
    let mut store = healthy();
    store.fault = Fault::LatestConflicts;
    assert_eq!(
        announced_by(&store),
        Outcome::Stopped {
            landed: all(),
            remaining: Vec::new(),
            reason: Stop::Store(
                "what php-mutation-gate last announced changed under each of 3 writes".to_owned()
            ),
        }
    );
    assert_eq!(latest_after(&store), None);
    store.fault = Fault::ReadsLatest;
    assert_eq!(
        announced_by(&store),
        Outcome::Stopped {
            landed: Vec::new(),
            remaining: Vec::new(),
            reason: Stop::Store("the store could not be reached: broken".to_owned()),
        }
    );
    store.fault = Fault::KeepsLatest;
    assert!(matches!(announced_by(&store), Outcome::Stopped { .. }));
    store.fault = Fault::Nothing;
    assert_eq!(announced_by(&store), Outcome::AlreadyAnnounced);
    assert!(latest_after(&store).is_some());
}

#[test]
fn a_store_that_keeps_no_latest_is_not_asked_to() {
    let mut store = healthy();
    store.fault = Fault::KeepsNoLatest;
    assert_eq!(announced_by(&store), Outcome::Sent { steps: all() });
    assert_eq!(latest_after(&store), None);
}

#[test]
fn a_held_run_keeps_nothing_as_latest() {
    let store = healthy();
    let clock = FakeClock::at(NOON);
    let key = Key::derive(&RouteId::new("releases"), &Identity::new("github.com/1/v1"));
    let held = Entry::new(key).claimed_by(
        "other",
        NOON,
        NOON.checked_add(SignedDuration::from_mins(5)).unwrap(),
    );
    pollster::block_on(store.put_entry(&held, None)).unwrap();
    let announced = pollster::block_on(run(
        &config(""),
        &store,
        &clock,
        &Script::default(),
        "v1",
        "r1",
    ));
    assert!(matches!(announced[0].outcome, Outcome::Held { .. }));
    assert_eq!(latest_after(&store), None);
}

#[test]
fn a_run_holds_its_claim_for_the_config_s_lease_and_writes_the_latest_as_often_as_it_says() {
    let store = Failing {
        fault: Fault::Releases,
        ..healthy()
    };
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]);
    let config = config("[announce]\nlease = \"1m\"\nlatest_attempts = 1\n");
    assert_eq!(config.announce.lease, SignedDuration::from_mins(1));
    pollster::block_on(run(
        &config,
        &store,
        &FakeClock::at(NOON),
        &script,
        "v1",
        "r1",
    ));
    let key = Key::derive(&RouteId::new("releases"), &Identity::new("github.com/1/v1"));
    let held = pollster::block_on(store.entry(&key))
        .unwrap()
        .unwrap()
        .value;
    assert_eq!(
        held.lease.map(|lease| lease.until),
        Some(NOON.checked_add(SignedDuration::from_mins(1)).unwrap())
    );
    assert_eq!(held.claimed, Some(NOON));
    let conflicting = Failing {
        fault: Fault::LatestConflicts,
        ..healthy()
    };
    let script = Script::answering(&[POSTED, CROSSPOSTED, THREADED, PINNED, WHO, NO_PINS]);
    let announced = pollster::block_on(run(
        &config,
        &conflicting,
        &FakeClock::at(NOON),
        &script,
        "v1",
        "r1",
    ));
    let Outcome::Stopped {
        reason: Stop::Store(reason),
        ..
    } = &announced[0].outcome
    else {
        panic!("{announced:?}");
    };
    assert_eq!(
        reason,
        "what php-mutation-gate last announced changed under each of 1 writes"
    );
}
