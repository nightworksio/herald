//! `[server]`: how `herald server` listens and what it takes on at once,
//! read with its defaults, and every value it cannot serve named by key.

use herald_config::{KeyCache, Root, Server, Uses, load};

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

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn errors(text: &str) -> String {
    load("herald.toml", text, &nothing, &crate::common::kinds())
        .unwrap_err()
        .to_string()
}

#[test]
fn a_config_without_a_server_table_serves_with_the_defaults() {
    let config = load("herald.toml", EXAMPLE, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(config.server, Server::default());
    assert_eq!(config.server.listen, "127.0.0.1:8080");
    assert_eq!(
        (
            config.server.jobs,
            config.server.queue,
            config.server.connections,
            config.server.body,
            config.server.fetches.get(),
            config.server.completions,
            config.server.keys_most,
        ),
        (8, 8, 256, 1_048_576, 4, 4, 1024)
    );
    assert_eq!(config.server.keys, KeyCache::Memory);
    assert_eq!(config.server.url, None);
    assert_eq!(config.server.root, Root::Page { entries: 10 });
    assert!(!config.server.keys_in_store());
    assert_eq!(config.server.keys_refreshed.as_secs(), 3_600);
    assert_eq!(config.server.keys_reread.as_secs(), 60);
    assert_eq!(config.server.silence.as_secs(), 30);
    assert_eq!(
        config.server.sessions,
        herald_config::HeldSessions {
            first_wait: jiff::SignedDuration::from_secs(1),
            longest_wait: jiff::SignedDuration::from_mins(1),
            jitter: true,
            stale: jiff::SignedDuration::from_mins(10),
        }
    );
    assert_eq!(
        (
            config.server.busy_retry.as_secs(),
            config.server.read.as_secs(),
            config.server.held.as_secs(),
            config.server.accept_pause.as_millis()
        ),
        (30, 30, 90, 100)
    );
}

#[test]
fn the_server_table_sets_every_limit() {
    let text = format!(
        "{EXAMPLE}\n[server]\nlisten = \"0.0.0.0:9000\"\nbase = \"/tools/herald\"\nurl = \"https://herald.example/tools/herald\"\nroot = \"none\"\njobs = 2\nqueue = 5\nconnections = 3\nbody = \"64KiB\"\nfetches = 5\ncompletions = 9\nsilence = \"45s\"\nbusy_retry = \"2m\"\nread = \"10s\"\nheld = \"20s\"\naccept_pause = \"250ms\"\n\n[server.sessions]\nfirst_wait = \"2s\"\nlongest_wait = \"5m\"\njitter = false\nstale = \"30m\"\n\n[server.keys]\ncache = \"store\"\nrefresh_after = \"30m\"\nreread_after = \"5m\"\nmost = 7\ndocument = \"128KiB\"\n\n[server.inbound]\nreplay_window = \"20m\"\nsignatures = 2\ncovered = 4\n\n[server.work]\nafter = \"1m\"\nspare = \"5s\"\nrequests = 100\nspare_requests = 6\n"
    );
    let config = load("herald.toml", &text, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.server,
        Server {
            listen: "0.0.0.0:9000".to_owned(),
            base: "/tools/herald".to_owned(),
            url: Some("https://herald.example/tools/herald".to_owned()),
            root: Root::Nothing,
            jobs: 2,
            queue: 5,
            connections: 3,
            body: 65_536,
            fetches: std::num::NonZeroUsize::new(5).unwrap(),
            completions: 9,
            silence: jiff::SignedDuration::from_secs(45),
            keys: KeyCache::Store,
            keys_refreshed: jiff::SignedDuration::from_mins(30),
            keys_reread: jiff::SignedDuration::from_mins(5),
            keys_most: 7,
            inbound: herald_core::Inbound {
                replay_window: jiff::SignedDuration::from_mins(20),
                signatures: 2,
                covered: 4,
                document: 131_072,
            },
            busy_retry: jiff::SignedDuration::from_mins(2),
            read: jiff::SignedDuration::from_secs(10),
            held: jiff::SignedDuration::from_secs(20),
            accept_pause: jiff::SignedDuration::from_millis(250),
            sessions: herald_config::HeldSessions {
                first_wait: jiff::SignedDuration::from_secs(2),
                longest_wait: jiff::SignedDuration::from_mins(5),
                jitter: false,
                stale: jiff::SignedDuration::from_mins(30),
            },
            work: herald_config::Work {
                after: Some(jiff::SignedDuration::from_mins(1)),
                spare: jiff::SignedDuration::from_secs(5),
                requests: std::num::NonZeroUsize::new(100),
                spare_requests: 6,
            },
        }
    );
    assert!(config.server.keys_in_store());
    let memory = format!("{EXAMPLE}\n[server.keys]\ncache = \"memory\"\n");
    let config = load("herald.toml", &memory, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(config.server.keys, KeyCache::Memory);
}

#[test]
fn work_limits_that_leave_no_send_room_are_refused_by_key() {
    let defaults = load("herald.toml", EXAMPLE, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(defaults.server.work, herald_config::Work::default());
    assert_eq!(
        herald_config::Work::default(),
        herald_config::Work {
            after: None,
            spare: jiff::SignedDuration::from_secs(10),
            requests: None,
            spare_requests: 4,
        }
    );
    let short = errors(&format!(
        "{EXAMPLE}\n[server.work]\nafter = \"10s\"\nrequests = 4\n"
    ));
    assert!(
        short.contains(
            "server.work.after: no send would start after the answer; make after longer than spare"
        ),
        "{short}"
    );
    assert!(
        short.contains(
            "server.work.requests: no send would start; make requests more than spare_requests"
        ),
        "{short}"
    );
    let room = format!("{EXAMPLE}\n[server.work]\nafter = \"11s\"\nrequests = 5\n");
    let config = load("herald.toml", &room, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(
        config.server.work.after,
        Some(jiff::SignedDuration::from_secs(11))
    );
    assert_eq!(config.server.work.requests, std::num::NonZeroUsize::new(5));
}

#[test]
fn a_server_bound_or_wait_that_cannot_be_kept_is_refused_by_key() {
    let wide = errors(&format!("{EXAMPLE}\n[server]\nbody = \"5MiB\"\n"));
    assert!(
        wide.contains("server.body: make it at most \"4MiB\", four times its default"),
        "{wide}"
    );
    for (key, value, most) in [
        ("replay_window", "\"21m\"", "\"20m\""),
        ("signatures", "17", "16"),
        ("covered", "65", "64"),
    ] {
        let past = errors(&format!("{EXAMPLE}\n[server.inbound]\n{key} = {value}\n"));
        assert!(
            past.contains(&format!("server.inbound.{key}: make it at most {most}")),
            "{past}"
        );
    }
    let heavy = errors(&format!(
        "{EXAMPLE}\n[server.keys]\ndocument = \"257KiB\"\n"
    ));
    assert!(
        heavy.contains("server.keys.document: make it at most \"256KiB\"; a key's document is read no further than that, and a setting may only lower it"),
        "{heavy}"
    );
    let at_most = format!("{EXAMPLE}\n[server.keys]\ndocument = \"256KiB\"\n");
    let config = load("herald.toml", &at_most, &nothing, &crate::common::kinds()).unwrap();
    assert_eq!(config.server.inbound.document, 262_144);
    for base in ["herald", "/herald/", "/", "/a//b", "/../x", "/he rald"] {
        let wrong = errors(&format!("{EXAMPLE}\n[server]\nbase = \"{base}\"\n"));
        assert!(
            wrong.contains(&format!(
                "server.base: \"{base}\" is not a path to serve under"
            )),
            "{wrong}"
        );
    }
    let unaddressed = errors(&format!("{EXAMPLE}\n[server]\nurl = \"herald.example\"\n"));
    assert!(
        unaddressed.contains("server.url: \"herald.example\" is not a web address"),
        "{unaddressed}"
    );
    let short = errors(&format!(
        "{EXAMPLE}\n[server]\nread = \"2m\"\nheld = \"1m\"\n"
    ));
    assert!(
        short.contains(
            "server.held: a connection is held at least as long as it may take to send its headers"
        ),
        "{short}"
    );
    let slow = load(
        "herald.toml",
        &format!("{EXAMPLE}\n[server]\nread = \"2m\"\n"),
        &nothing,
        &crate::common::kinds(),
    )
    .unwrap();
    assert_eq!(slow.server.held, jiff::SignedDuration::from_mins(2));
    let even = load(
            "herald.toml",
            &format!("{EXAMPLE}\n[server]\nread = \"1m\"\nheld = \"1m\"\n\n[server.sessions]\nfirst_wait = \"1m\"\nlongest_wait = \"1m\"\n"),
            &nothing, &crate::common::kinds(),
        )
        .unwrap();
    assert_eq!(even.server.held, even.server.read);
    assert_eq!(
        even.server.sessions.longest_wait,
        even.server.sessions.first_wait
    );
    let backwards = errors(&format!(
        "{EXAMPLE}\n[server.sessions]\nfirst_wait = \"2m\"\nlongest_wait = \"1m\"\n"
    ));
    assert!(
        backwards.contains("server.sessions.longest_wait: the longest wait is at least the first"),
        "{backwards}"
    );
    let bare = errors(&format!("{EXAMPLE}\n[server.inbound]\ncovered = 3\n"));
    assert!(
        bare.contains("server.inbound.covered: an ActivityPub signature covers at least 4 headers"),
        "{bare}"
    );
}

#[test]
fn a_server_table_that_cannot_be_served_is_refused_by_key() {
    let unbound = errors(&format!("{EXAMPLE}\n[server]\nlisten = \"localhost\"\n"));
    assert!(
            unbound.contains(
                "server.listen: \"localhost\" is not an address and a port; write one such as \"127.0.0.1:8080\""
            ),
            "{unbound}"
        );
    let idle = errors(&format!("{EXAMPLE}\n[server]\njobs = 0\n"));
    assert!(idle.contains("server.jobs"), "{idle}");
    let huge = errors(&format!("{EXAMPLE}\n[server]\nbody = \"1GB\"\n"));
    assert!(huge.contains("server.body"), "{huge}");
    assert!(huge.contains("\"512KiB\" or \"1MiB\""), "{huge}");
    let unkept = errors(&format!(
        "{}\n[server.keys]\ncache = \"store\"\n",
        EXAMPLE.replace(
            "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }",
            "kind = \"markers\""
        )
    ));
    assert!(
            unkept.contains(
                "server.keys.cache: the markers store keeps no keys; keep them in \"memory\", or give a store that keeps records"
            ),
            "{unkept}"
        );
    let cached = |keeps: &str| {
        format!(
            "{}\n[server.keys]\ncache = \"store\"\n",
            EXAMPLE.replace(
                "kind = \"git-branch\"",
                &format!("kind = \"actions-cache\"\n{keeps}")
            )
        )
    };
    let uncached = errors(&cached(""));
    assert!(
            uncached.contains(
                "server.keys.cache: the actions-cache store keeps no keys; keep them in \"memory\", or add \"keys\" to its keeps"
            ),
            "{uncached}"
        );
    assert!(
        load(
            "herald.toml",
            &cached("keeps = [\"keys\"]"),
            &nothing,
            &crate::common::kinds()
        )
        .is_ok()
    );
    let stray = errors(&format!("{EXAMPLE}\n[server]\nport = 80\n"));
    assert!(stray.contains("server.port"), "{stray}");
}

#[test]
fn a_forge_source_names_the_secret_its_webhooks_are_signed_with() {
    let hooked = EXAMPLE.replace(
            "repository = \"nightworksio/php-mutation-gate\"",
            "repository = \"nightworksio/php-mutation-gate\"\nwebhook = { secret = \"HERALD_WEBHOOK\" }",
        );
    let config = load("herald.toml", &hooked, &nothing, &crate::common::kinds()).unwrap();
    assert!(config.secrets().contains("HERALD_WEBHOOK"));
    assert_eq!(
        config
            .sources
            .values()
            .next()
            .and_then(|source| source.webhook())
            .map(|named| named.secret.as_str()),
        Some("HERALD_WEBHOOK")
    );
}

#[test]
fn each_run_reads_the_secrets_its_work_needs_and_each_is_named_by_its_keys() {
    let hooked = EXAMPLE
            .replace(
                "repository = \"nightworksio/php-mutation-gate\"",
                "repository = \"nightworksio/php-mutation-gate\"\ntoken = { secret = \"GITHUB_TOKEN\" }\nwebhook = { secret = \"HERALD_WEBHOOK\" }",
            )
            .replace(
                "[sources.gate]",
                "[markers]\nkey = { secret = \"HERALD_MARKER_SECRET\" }\n\n[sources.gate]",
            );
    let config = load("herald.toml", &hooked, &nothing, &crate::common::kinds()).unwrap();
    let used = |uses| config.secrets_used(uses).into_iter().collect::<Vec<_>>();
    assert_eq!(
        used(Uses::Announces),
        ["HERALD_DISCORD_TOKEN", "HERALD_MARKER_SECRET"]
    );
    assert_eq!(
        used(Uses::Polls),
        [
            "GITHUB_TOKEN",
            "HERALD_DISCORD_TOKEN",
            "HERALD_MARKER_SECRET"
        ]
    );
    assert_eq!(
        used(Uses::Serves),
        [
            "GITHUB_TOKEN",
            "HERALD_DISCORD_TOKEN",
            "HERALD_MARKER_SECRET",
            "HERALD_WEBHOOK"
        ]
    );
    assert!(config.secrets().contains("HERALD_STORE_KEY"));
    assert_eq!(
        config.keys_naming("HERALD_DISCORD_TOKEN"),
        ["destinations.discord.token"]
    );
    assert_eq!(
        config.keys_naming("HERALD_WEBHOOK"),
        ["sources.gate.webhook"]
    );
    assert_eq!(config.keys_naming("UNNAMED"), Vec::<String>::new());
}

fn chart_keys(values: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut path: Vec<(usize, String)> = Vec::new();
    for line in values.lines() {
        let Some((key, _)) = line.split_once(':') else {
            continue;
        };
        let name = key.trim_start();
        if name.is_empty() || name.starts_with('#') || name.contains(' ') {
            continue;
        }
        let depth = key.len() - name.len();
        path.retain(|(at, _)| *at < depth);
        path.push((depth, name.to_owned()));
        let dotted: Vec<&str> = path.iter().map(|(_, name)| name.as_str()).collect();
        if matches!(dotted.first(), Some(&("server" | "schedule"))) && dotted.len() > 1 {
            keys.push(dotted.join("."));
        }
    }
    keys.sort();
    keys
}

#[test]
fn the_helm_chart_has_a_value_for_each_server_and_schedule_key() {
    let settings = include_str!("../../../../.docs/settings.md");
    let mut settings: Vec<String> = settings
        .lines()
        .filter_map(|row| row.strip_prefix("| `")?.split_once('`'))
        .map(|(key, _)| key.to_owned())
        .filter(|key| key.starts_with("server.") || key.starts_with("schedule."))
        .collect();
    settings.sort();
    let shaped: Vec<String> = settings
        .windows(2)
        .filter(|pair| pair[0] == pair[1])
        .map(|pair| format!("{}.", pair[0]))
        .collect();
    settings.retain(|key| !shaped.iter().any(|shape| key.starts_with(shape)));
    settings.dedup();
    assert_eq!(
        chart_keys(include_str!("../../../../deploy/helm/herald/values.yaml")),
        settings,
        "deploy/helm/herald/values.yaml writes each [server] and [schedule] key (ADR-0009)"
    );
}

fn root(written: &str) -> Root {
    load(
        "herald.toml",
        &format!("{EXAMPLE}\n[server]\nroot = {written}\n"),
        &nothing,
        &crate::common::kinds(),
    )
    .unwrap()
    .server
    .root
}

#[test]
fn the_root_answers_herald_s_page_none_or_a_redirect_to_a_web_address() {
    assert_eq!(root("\"page\""), Root::Page { entries: 10 });
    assert_eq!(root("{ entries = 0 }"), Root::Page { entries: 0 });
    assert_eq!(root("{ entries = 80 }"), Root::Page { entries: 80 });
    assert_eq!(root("\"none\""), Root::Nothing);
    for (written, kept) in [
        ("https://herald.build", "https://herald.build/"),
        (
            "https://Docs.Example/herald?from=root#top",
            "https://docs.example/herald?from=root#top",
        ),
        ("http://127.0.0.1:8080/", "http://127.0.0.1:8080/"),
        ("http://localhost/", "http://localhost/"),
        ("http://[::1]:3000", "http://[::1]:3000/"),
    ] {
        assert_eq!(
            root(&format!("{{ redirect = \"{written}\" }}")),
            Root::Redirect(kept.to_owned()),
            "{written}"
        );
    }
}

#[test]
fn a_redirect_from_the_root_to_no_safe_web_address_is_named() {
    for written in [
        "http://herald.example",
        "ftp://herald.example",
        "/elsewhere",
        "herald.example",
        "javascript:alert(1)",
        " https://herald.example",
    ] {
        let wrong = errors(&format!(
            "{EXAMPLE}\n[server]\nroot = {{ redirect = \"{written}\" }}\n"
        ));
        assert!(
            wrong.contains(&format!("server.root: \"{written}\" is no address to send / to; write an https:// address naming no user, or plain http:// on a loopback host")),
            "{written}: {wrong}"
        );
    }
    let kept_back = errors(&format!(
        "{EXAMPLE}\n[server]\nroot = {{ redirect = \"https://user:secret@herald.example\" }}\n"
    ));
    assert!(
        kept_back.contains("server.root: an address kept back, as it may hold a password or a token, is no address to send / to"),
        "{kept_back}"
    );
    assert!(!kept_back.contains("user:secret"), "{kept_back}");
    let many = errors(&format!("{EXAMPLE}\n[server]\nroot = {{ entries = 81 }}\n"));
    assert!(
        many.contains("server.root.entries: the page tells at most 80 entries, a feed's longest page; make entries at most that"),
        "{many}"
    );
    for written in [
        "\"pages\"",
        "{ redirect = \"https://a.example\", code = 301 }",
        "{ entries = 3, redirect = \"https://a.example\" }",
        "{ entries = -1 }",
        "true",
    ] {
        let wrong = errors(&format!("{EXAMPLE}\n[server]\nroot = {written}\n"));
        assert!(wrong.contains("root"), "{written}: {wrong}");
    }
}
