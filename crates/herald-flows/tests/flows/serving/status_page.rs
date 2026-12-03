//! The operator's status page: served only where `[status] serve` says,
//! the page to the viewer the proxy names, the JSON to a token scoped to
//! `status:read`, every reply uncached, unframed and unreferred
//! (ADR-0099).

use herald_config::StatusAccess;
use herald_core::{ActivityDay, Happened, Happening, Routed, Routing, RunKind, Visibility};
use herald_ports::Activity as _;

use super::*;

const TOKEN: &str = "status-reader";
const PROXY: &str = "10.0.0.2";
const VIEWER: [(&str, &str); 2] = [("Host", "herald.example"), ("X-Forwarded-User", "ada")];

fn served() -> World {
    let text = format!(
        "{}[status]\nserve = true\naccess = \"proxy\"\ntokens = [\"sha256:{}\"]\n[status.proxy]\nheader = \"X-Forwarded-User\"\nfrom = [\"{PROXY}\"]\n",
        config_text(),
        herald_core::digest(TOKEN)
    );
    let config = load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let world = World::with(config, Script::default());
    let mut day = ActivityDay::of(at());
    day.entries = vec![Happened {
        at: at(),
        run: RunKind::Server,
        did: Happening::Event {
            source: "gate".to_owned(),
            identity: "github:cli/cli#7".to_owned(),
            kind: "release".to_owned(),
            project: "cli/cli".to_owned(),
            visibility: Some(Visibility::Public),
            routes: vec![Routed {
                route: "followed".to_owned(),
                outcome: Routing::Sent,
                steps: 1,
            }],
        },
    }];
    pollster::block_on(world.store.inner.put_activity_day(&day, None)).unwrap();
    world
}

fn from<'a>(path: &'a str, peer: &str, headers: &'a [(&'a str, &'a str)]) -> Inbound<'a> {
    Inbound {
        headers,
        peer: Some(peer.parse().unwrap()),
        ..get(path)
    }
}

fn header<'a>(answered: &'a Answered, name: &str) -> Option<&'a str> {
    answered
        .reply
        .headers
        .iter()
        .find(|(named, _)| named == name)
        .map(|(_, value)| value.as_str())
}

fn guarded(answered: &Answered) {
    for (name, value) in herald_pages::HEADERS {
        assert_eq!(header(answered, name), Some(value), "{name}: {answered:?}");
    }
}

#[test]
fn a_server_not_told_to_serve_the_page_serves_none_of_its_paths() {
    let world = World::new(Script::default());
    for path in [
        "/herald/status",
        "/herald/status.json",
        "/herald/status.css",
    ] {
        assert_eq!(
            said(&world.answer(&from(path, PROXY, &VIEWER))),
            (404, TEXT, "herald serves no such path here".to_owned()),
            "{path}"
        );
    }
}

#[test]
fn the_page_is_shown_to_the_viewer_the_proxy_names_and_to_no_one_else() {
    let world = served();
    let shown = world.answer(&from("/herald/status", PROXY, &VIEWER));
    let (status, kind, body) = said(&shown);
    assert_eq!((status, kind), (200, "text/html; charset=utf-8"));
    assert!(
        body.contains("<td>gate release github:cli/cli#7 of cli/cli</td>"),
        "{body}"
    );
    assert!(body.contains("href=\"status.css\""), "{body}");
    guarded(&shown);
    let mapped = world.answer(&from("/herald/status", "::ffff:10.0.0.2", &VIEWER));
    assert_eq!(mapped.reply.status, 200);
    for (refused, why) in [
        (
            from("/herald/status", "10.0.0.3", &VIEWER),
            "the request came from an address the config names no proxy at",
        ),
        (
            from("/herald/status", PROXY, &[("Host", "herald.example")]),
            "the request carries no identity in the proxy's header",
        ),
        (
            Inbound {
                headers: &VIEWER,
                ..get("/herald/status")
            },
            "the host names no address the request came from",
        ),
    ] {
        let answered = world.answer(&refused);
        assert_eq!(answered.reply.status, 403, "{why}");
        assert_eq!(answered.refused.as_deref(), Some(why));
        assert!(!String::from_utf8_lossy(&answered.reply.body).contains("cli/cli"));
        guarded(&answered);
    }
}

#[test]
fn the_json_is_read_only_with_a_token_scoped_to_status_read() {
    let world = served();
    let bearer = format!("Bearer {TOKEN}");
    let presented = [("Authorization", bearer.as_str())];
    let read = world.answer(&from("/herald/status.json", "192.0.2.9", &presented));
    let (status, kind, body) = said(&read);
    assert_eq!((status, kind), (200, "application/json"));
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["entries"][0]["event"]["identity"], "github:cli/cli#7");
    guarded(&read);
    for headers in [
        &[][..],
        &[("Authorization", "Bearer other-token")][..],
        &[("Authorization", "Bearer ")][..],
        &[("Authorization", "Basic c3RhdHVz")][..],
    ] {
        let refused = world.answer(&from("/herald/status.json", PROXY, headers));
        assert_eq!(refused.reply.status, 401, "{headers:?}");
        assert_eq!(header(&refused, "www-authenticate"), Some("Bearer"));
        guarded(&refused);
    }
    let viewer = world.answer(&from("/herald/status.json", PROXY, &VIEWER));
    assert_eq!(viewer.reply.status, 401);
}

#[test]
fn the_stylesheet_is_herald_s_own_and_every_path_takes_get_alone() {
    let world = served();
    let style = world.answer(&get("/herald/status.css"));
    assert_eq!(
        (style.reply.status, style.reply.kind),
        (200, "text/css; charset=utf-8")
    );
    assert_eq!(style.reply.body, herald_pages::STYLE.as_bytes());
    guarded(&style);
    for path in [
        "/herald/status",
        "/herald/status.json",
        "/herald/status.css",
    ] {
        let posted = world.answer(&Inbound {
            method: "POST",
            ..from(path, PROXY, &VIEWER)
        });
        assert_eq!(allowed(&posted), Some("GET"), "{path}");
        guarded(&posted);
    }
}

#[test]
fn a_page_with_no_record_to_read_or_an_access_herald_does_not_serve_shows_nothing() {
    let mut world = served();
    world.store.fault = Fault::ReadsActivity;
    let unread = world.answer(&from("/herald/status", PROXY, &VIEWER));
    assert_eq!(unread.reply.status, 503);
    assert!(
        unread
            .refused
            .as_deref()
            .is_some_and(|why| why.starts_with("the activity record could not be read")),
        "{unread:?}"
    );
    world.store.fault = Fault::KeepsNoActivity;
    let unkept = world.answer(&from("/herald/status", PROXY, &VIEWER));
    assert_eq!(unkept.reply.status, 404);
    world.store.fault = Fault::Nothing;
    world.config.retention.activity = None;
    assert_eq!(
        world
            .answer(&from("/herald/status", PROXY, &VIEWER))
            .reply
            .status,
        404
    );
    for access in [StatusAccess::Link, StatusAccess::SignIn] {
        let mut world = served();
        world.config.status.access = access;
        let refused = world.answer(&from("/herald/status", PROXY, &VIEWER));
        assert_eq!(refused.reply.status, 403);
        assert_eq!(
            refused.refused.as_deref(),
            Some("herald serves the status page with access = \"proxy\" alone")
        );
    }
}
