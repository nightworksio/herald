//! What `/` answers, as `[server] root` says: herald's page, linking only
//! what the host already serves to anyone; a redirect; or no page. And
//! herald's mark and crab, served alike everywhere, the mark an actor's
//! avatar.

use super::*;

const STATUS_TOKEN: &str = "status-token";
const PRIVATE_CHANNEL: &str = "1566200000000000200";
const PROXY_PEER: &str = "10.0.0.2";

fn loaded(text: &str) -> Config {
    load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn full(extra: &str) -> String {
    let routes = format!(
        r#"[destinations.discord]
kind = "discord"
token = {{ secret = "HERALD_DISCORD_TOKEN" }}
[destinations.releases]
kind = "herald"
page = 2
[[routes]]
id = "private-channel-route"
sources = ["gate"]
destination = "discord"
channel = "{PRIVATE_CHANNEL}"
template = "t"
[[routes]]
id = "fed"
sources = ["gate"]
destination = "releases"
[[routes]]
id = "projects"
sources = ["gate"]
destination = "fedi"
template = "t"
actor = "{{{{ event.project | replace('/', '_') }}}}"
[apps.ci]"#
    );
    format!(
        "{}[federation]\ndomain = \"herald.example\"\nkeys = [{{ secret = \"HERALD_KEY_NEW\" }}]\n[status]\nserve = true\naccess = \"proxy\"\ntokens = [\"sha256:{}\"]\n[status.proxy]\nheader = \"X-Forwarded-User\"\nfrom = [\"{PROXY_PEER}\"]\n{extra}",
        config_text().replace("[apps.ci]", &routes),
        herald_core::digest(STATUS_TOKEN)
    )
}

fn served(extra: &str) -> World {
    World::with(loaded(&full(extra)), Script::default())
}

fn on(host: &'static [(&'static str, &'static str)], path: &'static str) -> Inbound<'static> {
    Inbound {
        headers: host,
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

fn page(answered: &Answered) -> String {
    let (status, kind, body) = said(answered);
    assert_eq!((status, kind), (200, "text/html; charset=utf-8"), "{body}");
    for (name, value) in herald_pages::FRONT_HEADERS {
        assert_eq!(header(answered, name), Some(value), "{name}");
    }
    body
}

fn hrefs(page: &str) -> Vec<String> {
    page.split(" href=\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"').map(|(value, _)| value.to_owned()))
        .collect()
}

#[test]
fn the_page_on_the_instance_s_domain_links_only_what_the_domain_serves_to_anyone() {
    let world = served("");
    let shown = page(&world.answer(&get("/")));
    let (status, _, document) = said(&world.answer(&get("/.well-known/herald")));
    assert_eq!(status, 200, "{document}");
    let document: serde_json::Value = serde_json::from_str(&document).unwrap();
    let listed: Vec<&str> = document["feeds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feed| feed["url"].as_str().unwrap())
        .collect();
    assert_eq!(listed, ["https://herald.example/v1/feeds/releases"]);
    assert_eq!(
        hrefs(&shown),
        [
            "/mark.png",
            "https://herald.example/.well-known/herald",
            "/releases/releases",
            listed[0],
            "https://herald.example/users/deploys",
            ACTOR,
            "https://github.com/nightworksio/herald",
        ]
    );
    assert!(shown.contains("<h1>herald.<wbr>example</h1>"), "{shown}");
    assert!(shown.contains(">@deploys@herald.example</a>"), "{shown}");
    assert!(
        shown.contains(">@php-mutation-gate@herald.example</a>"),
        "{shown}"
    );
    assert!(shown.contains("status page is served here"), "{shown}");
    for name in ["deploys", "php-mutation-gate"] {
        let path = format!("/users/{name}");
        let (status, _, body) = said(&world.answer(&get(&path)));
        assert_eq!(status, 200, "{name}: {body}");
        let query = format!("resource=acct:{name}@herald.example");
        let fingered = world.answer(&Inbound {
            query: Some(&query),
            ..get("/.well-known/webfinger")
        });
        assert_eq!(fingered.reply.status, 200, "{name}");
    }
    for private in [
        PRIVATE_CHANNEL,
        "private-channel-route",
        "discord",
        "hunter2",
        "HERALD_",
        "event.project",
        "cli/cli",
        "night works",
        "X-Forwarded-User",
        PROXY_PEER,
        &herald_core::digest(STATUS_TOKEN),
        &herald_core::digest(APP_TOKEN),
        "/status",
    ] {
        assert!(!shown.contains(private), "{private}: {shown}");
    }
}

#[test]
fn a_page_on_another_host_names_and_links_nothing_of_the_instance() {
    let world = served("");
    let shown = page(&world.answer(&on(&[("Host", "other.example")], "/")));
    assert_eq!(
        hrefs(&shown),
        ["/mark.png", "https://github.com/nightworksio/herald"]
    );
    assert!(shown.contains("<h1>herald</h1>"), "{shown}");
    assert!(!shown.contains("herald.example"), "{shown}");
    assert!(
        shown.contains("Nothing herald publishes is served at this address."),
        "{shown}"
    );
    let unnamed = page(&world.answer(&on(&[], "/")));
    assert_eq!(unnamed, shown);
}

#[test]
fn a_page_on_an_actor_s_domain_with_no_instance_lists_its_actors_alone() {
    let world = World::new(Script::default());
    let shown = page(&world.answer(&get("/")));
    assert_eq!(
        hrefs(&shown),
        [
            "/mark.png",
            "https://herald.example/users/deploys",
            ACTOR,
            "https://github.com/nightworksio/herald",
        ]
    );
    assert!(shown.contains("<h1>herald.<wbr>example</h1>"), "{shown}");
    assert!(!shown.contains("well-known"), "{shown}");
    assert!(!shown.contains("status page"), "{shown}");
}

#[test]
fn an_actor_two_destinations_name_is_served_by_neither_and_listed_by_neither() {
    let text = config_text().replace(
        "[apps.ci]",
        r#"[destinations.other]
kind = "activitypub"
domain = "herald.example"
key = { secret = "HERALD_ACTIVITYPUB_KEY" }
[[routes]]
id = "twice"
sources = ["gate"]
destination = "other"
template = "t"
actor = "deploys"
[apps.ci]"#,
    );
    let world = World::with(loaded(&text), Script::default());
    assert_eq!(world.answer(&get("/users/deploys")).reply.status, 404);
    let shown = page(&world.answer(&get("/")));
    assert_eq!(
        hrefs(&shown),
        ["/mark.png", ACTOR, "https://github.com/nightworksio/herald",]
    );
}

#[test]
fn an_actor_of_the_same_name_on_another_domain_is_not_listed_on_this_one() {
    let text = config_text().replace(
        "[apps.ci]",
        r#"[destinations.elsewhere]
kind = "activitypub"
domain = "other.example"
key = { secret = "HERALD_ACTIVITYPUB_KEY" }
[[routes]]
id = "other-deploys"
sources = ["gate"]
destination = "elsewhere"
template = "t"
actor = "deploys"
[apps.ci]"#,
    );
    let world = World::with(loaded(&text), Script::default());
    let shown = page(&world.answer(&get("/")));
    assert_eq!(
        hrefs(&shown),
        [
            "/mark.png",
            "https://herald.example/users/deploys",
            ACTOR,
            "https://github.com/nightworksio/herald",
        ]
    );
    assert!(!shown.contains("other.example"), "{shown}");
}

#[test]
fn the_page_lies_under_the_base_and_takes_get_alone() {
    let world = served("[server]\nbase = \"/tools\"\n");
    for path in ["/tools", "/tools/"] {
        let shown = page(&world.answer(&get(path)));
        assert_eq!(hrefs(&shown)[0], "/tools/mark.png", "{path}");
    }
    assert_eq!(world.answer(&get("/")).reply.status, 404);
    let posted = world.answer(&Inbound {
        method: "POST",
        ..get("/tools/")
    });
    assert_eq!(posted.reply.status, 405);
    assert_eq!(header(&posted, "allow"), Some("GET"));
}

#[test]
fn a_root_set_to_none_answers_as_a_path_herald_does_not_serve() {
    let world = served("[server]\nroot = \"none\"\n");
    for method in ["GET", "POST"] {
        let answered = world.answer(&Inbound { method, ..get("/") });
        assert_eq!(
            said(&answered),
            (404, TEXT, "herald serves no such path here".to_owned()),
            "{method}"
        );
    }
}

#[test]
fn a_root_set_to_redirect_sends_a_get_to_its_address() {
    let world = served("[server]\nroot = { redirect = \"https://herald.build\" }\n");
    let sent = world.answer(&get("/"));
    assert_eq!(sent.reply.status, 303);
    assert_eq!(header(&sent, "location"), Some("https://herald.build/"));
    let posted = world.answer(&Inbound {
        method: "POST",
        ..get("/")
    });
    assert_eq!(posted.reply.status, 405);
    assert_eq!(header(&posted, "allow"), Some("GET"));
}

#[test]
fn herald_s_mark_and_crab_are_served_whatever_the_root_answers() {
    let world = served("[server]\nroot = \"none\"\n");
    let mark = world.answer(&on(&[], "/mark.png"));
    assert_eq!(
        (
            mark.reply.status,
            mark.reply.kind,
            mark.reply.body.as_slice()
        ),
        (200, "image/png", herald_pages::MARK_PNG)
    );
    for (name, value) in herald_pages::IMAGE_HEADERS {
        assert_eq!(header(&mark, name), Some(value), "{name}");
    }
    let crab = world.answer(&on(&[], "/crab.png"));
    assert_eq!(
        (
            crab.reply.status,
            crab.reply.kind,
            crab.reply.body.as_slice()
        ),
        (200, "image/png", herald_pages::CRAB_PNG)
    );
    for path in ["/mark.png", "/crab.png"] {
        let posted = world.answer(&Inbound {
            method: "POST",
            ..get(path)
        });
        assert_eq!(posted.reply.status, 405, "{path}");
    }
}

#[test]
fn an_actor_s_avatar_is_herald_s_mark_as_the_host_serves_it() {
    let world = served("");
    let (status, _, body) = said(&world.answer(&get("/users/deploys")));
    assert_eq!(status, 200, "{body}");
    let document: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        document["icon"],
        serde_json::json!({
            "type": "Image",
            "mediaType": "image/png",
            "url": "https://herald.example/mark.png",
        })
    );
    let icon = world.answer(&get("/mark.png"));
    assert_eq!((icon.reply.status, icon.reply.kind), (200, "image/png"));
}

fn envelope(identity: &str, title: &str, visibility: &str, occurred: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "herald:Event",
        "visibility": visibility,
        "identity": identity,
        "kind": "release",
        "project": "nightworksio/herald",
        "title": title,
        "body": format!("## {title}\n\n- notes of {title}"),
        "links": { "release": format!("https://github.com/nightworksio/herald/releases/{identity}") },
        "occurred": occurred,
    })
}

fn fed(world: &World, feed: &str, envelopes: Vec<serde_json::Value>) {
    use herald_ports::Published as _;
    let feed_of = envelopes
        .into_iter()
        .fold(herald_core::Feed::default(), |kept, envelope| {
            kept.entered(envelope, 100)
        });
    pollster::block_on(world.store.inner.put_feed(
        &herald_core::DestinationName::new(feed),
        &feed_of,
        None,
    ))
    .unwrap();
}

fn announced(world: &World) {
    fed(
        world,
        "releases",
        vec![
            envelope("v1", "herald 1.0.0", "public", "2026-12-01T10:00:00Z"),
            envelope("v2", "private 2.0.0", "private", "2026-12-02T10:00:00Z"),
            envelope("v3", "internal 3.0.0", "internal", "2026-12-03T10:00:00Z"),
            serde_json::json!({ "type": "herald:Tombstone", "identity": "v0", "deleted": "2026-12-04T10:00:00Z" }),
            envelope("v4", "herald 1.1.0", "public", "2026-12-05T10:00:00Z"),
        ],
    );
    fed(
        world,
        "unlisted",
        vec![envelope(
            "v9",
            "unlisted 9.0.0",
            "public",
            "2026-12-09T10:00:00Z",
        )],
    );
}

#[test]
fn the_page_tells_the_newest_public_entries_of_the_feeds_the_discovery_document_lists() {
    let world = served("");
    let before = page(&world.answer(&get("/")));
    assert!(!before.contains("<article"), "{before}");
    announced(&world);
    let shown = page(&world.answer(&get("/")));
    assert!(
        shown.contains(
            "<a href=\"https://github.com/nightworksio/herald/releases/v4\">herald 1.1.0</a>"
        ),
        "{shown}"
    );
    assert!(shown.contains(">herald 1.0.0</a>"), "{shown}");
    assert!(
        shown.find("herald 1.1.0") < shown.find("herald 1.0.0"),
        "{shown}"
    );
    assert!(shown.contains("<h2>herald 1.1.0</h2>"), "{shown}");
    for unshown in [
        "private 2.0.0",
        "internal 3.0.0",
        "unlisted 9.0.0",
        "releases/v0",
    ] {
        assert!(!shown.contains(unshown), "{unshown}: {shown}");
    }
    let first = served("[server]\nroot = { entries = 1 }\n");
    announced(&first);
    let one = page(&first.answer(&get("/")));
    assert_eq!(one.matches("<article").count(), 1, "{one}");
    assert!(one.contains("herald 1.1.0"), "{one}");
    let links = served("[server]\nroot = { entries = 0 }\n");
    announced(&links);
    let bare = page(&links.answer(&get("/")));
    assert!(!bare.contains("<article"), "{bare}");
    assert!(bare.contains("/v1/feeds/releases"), "{bare}");
}

#[test]
fn a_feed_the_store_cannot_read_tells_nothing_and_the_page_still_answers() {
    let mut world = served("");
    announced(&world);
    world.store.fault = Fault::ReadsFeeds;
    let shown = page(&world.answer(&get("/")));
    assert!(!shown.contains("<article"), "{shown}");
}

fn archived(world: &World, target: &str) -> String {
    let (path, query) = target
        .split_once('?')
        .map_or((target, None), |(path, query)| (path, Some(query)));
    page(&world.answer(&Inbound { query, ..get(path) }))
}

#[test]
fn each_feed_s_archive_pages_back_through_its_public_entries_alone() {
    let world = served("");
    announced(&world);
    let first = archived(&world, "/releases/releases");
    assert_eq!(first, archived(&world, "/releases"));
    assert_eq!(first.matches("<article").count(), 1, "{first}");
    assert!(first.contains(">herald 1.1.0</a>"), "{first}");
    assert!(
        first.contains("<a href=\"/releases/releases?before=4\" rel=\"next\">Older entries</a>"),
        "{first}"
    );
    let second = archived(&world, "/releases/releases?before=4");
    assert!(
        second.contains("This page of the feed holds no public entry."),
        "{second}"
    );
    assert!(second.contains("?before=2\" rel=\"next\""), "{second}");
    let third = archived(&world, "/releases/releases?before=2");
    assert!(third.contains(">herald 1.0.0</a>"), "{third}");
    assert!(!third.contains("Older entries"), "{third}");
    for shown in [&first, &second, &third] {
        for unshown in [
            "private 2.0.0",
            "internal 3.0.0",
            "unlisted 9.0.0",
            "releases/v0",
        ] {
            assert!(!shown.contains(unshown), "{unshown}: {shown}");
        }
    }
    let front = page(&world.answer(&get("/")));
    assert!(
        front.contains("<a href=\"/releases\">Every announcement</a>"),
        "{front}"
    );
    assert!(
        front.contains("<a href=\"/releases/releases\">releases</a>"),
        "{front}"
    );
}

#[test]
fn an_archive_is_served_only_of_a_listed_feed_on_the_instance_s_domain_beside_the_page() {
    let world = served("");
    announced(&world);
    for (method, host, path, status) in [
        ("GET", "herald.example", "/releases/unlisted", 404),
        ("GET", "herald.example", "/releases/nothing", 404),
        ("GET", "herald.example", "/releases/releases?before=x", 404),
        ("GET", "other.example", "/releases", 404),
        ("GET", "herald.example", "/releasesx", 404),
        ("POST", "herald.example", "/releases", 405),
    ] {
        let headers: &[(&str, &str)] = &[("Host", host)];
        let (path, query) = path
            .split_once('?')
            .map_or((path, None), |(path, query)| (path, Some(query)));
        let answered = world.answer(&Inbound {
            method,
            path,
            query,
            headers,
            body: &[],
            peer: None,
        });
        assert_eq!(answered.reply.status, status, "{method} {host} {path}");
    }
    for root in ["\"none\"", "{ redirect = \"https://herald.build\" }"] {
        let elsewhere = served(&format!("[server]\nroot = {root}\n"));
        assert_eq!(
            elsewhere.answer(&get("/releases")).reply.status,
            404,
            "{root}"
        );
    }
    let mut broken = served("");
    broken.store.fault = Fault::ReadsFeeds;
    assert_eq!(broken.answer(&get("/releases")).reply.status, 503);
}
