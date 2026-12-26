//! The marks a Discord post carries in its link: a post any released herald
//! made is found by them, and the marks written are the ones it finds.

use herald_core::{Announcement, Entry, Facts, Marks, ReadBack, Step};
use herald_dest_discord::{Credential, Discord, DiscordMarkers, RouteOptions};
use herald_ports::Markers;
use herald_testing::ScriptedHttp;
use herald_testing::sample::{announcement, delivery, marker, route_marker};
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

/// What each link's fragment reads as a released herald writes it, for the
/// sample route and announcement.
const FRAGMENT: &str = "#herald-b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6.a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5";

/// Links an announcement leads to, and each as a released herald's post
/// carries it before its marks.
const LINKS: [(&str, &str); 6] = [
    (
        "https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0",
        "https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0",
    ),
    (
        "https://github.com/o/r/pull/7#issuecomment-12",
        "https://github.com/o/r/pull/7",
    ),
    (
        "https://github.com/o/r/pull/7#herald-old.mark",
        "https://github.com/o/r/pull/7",
    ),
    (
        "https://example.org/r?tag=v1&x=%2F(a)",
        "https://example.org/r?tag=v1&x=%2F(a)",
    ),
    ("https://example.org", "https://example.org"),
    ("http://127.0.0.1:8080/r", "http://127.0.0.1:8080/r"),
];

fn bot(forum: bool) -> Discord {
    Discord::new(
        Credential::Bot(Secret::stand_in("HERALD_DISCORD_TOKEN")),
        RouteOptions {
            channel: Some("1566184281406177531".to_owned()),
            forum,
            ..RouteOptions::default()
        },
        None,
    )
}

fn webhook(forum: bool) -> Discord {
    Discord::new(
        Credential::Webhook(Secret::named(
            "HERALD_DISCORD_WEBHOOK",
            "https://discord.com/api/webhooks/1/hook",
        )),
        RouteOptions {
            forum,
            ..RouteOptions::default()
        },
        None,
    )
}

fn leading(link: &str) -> Announcement {
    Announcement {
        link: Some(link.to_owned()),
        ..announcement()
    }
}

/// The link of the post `discord` sends for `announcement`.
fn link(discord: &Discord, announcement: &Announcement) -> String {
    let request = discord
        .request(
            &Step::Post,
            announcement,
            &delivery("1566190000000000001"),
            &Entry::new(announcement.key),
        )
        .unwrap();
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    let message = body.get("message").unwrap_or(&body);
    message["embeds"][0]["url"].as_str().unwrap().to_owned()
}

fn answered(body: &Value) -> Response {
    Response::new(200, Headers::new(), body.to_string().into_bytes())
}

/// What a bot reads back of a channel holding one message of its own, whose
/// embed leads to `url`.
fn found(url: &str) -> Option<Entry> {
    let http = ScriptedHttp::new(vec![
        answered(&json!({ "id": "9" })),
        answered(&json!([{
            "id": "1566200000000000001",
            "type": 0,
            "author": { "id": "9" },
            "timestamp": "2026-10-31T12:00:01.000000+00:00",
            "embeds": [{ "url": url }],
        }])),
    ]);
    let discord = bot(false).reading_back(ReadBack::new(1).unwrap());
    let markers = DiscordMarkers::new(&discord, http);
    pollster::block_on(markers.entry(&announcement().key, &marker())).unwrap()
}

#[test]
fn a_post_carries_the_very_link_a_released_herald_writes_and_finds() {
    for (written, page) in LINKS {
        for discord in [bot(false), bot(true), webhook(false), webhook(true)] {
            let url = link(&discord, &leading(written));
            assert_eq!(url, format!("{page}{FRAGMENT}"), "{discord:?}");
            assert_eq!(
                Marks::carried(&url),
                Some((route_marker().as_str(), marker().as_str()))
            );
        }
    }
}

#[test]
fn a_post_a_released_herald_made_is_found_by_the_marks_in_its_link() {
    let posted = Entry::new(announcement().key).landed(
        Step::Post,
        Facts {
            message: Some("1566200000000000001".to_owned()),
            ..Facts::default()
        },
    );
    for (_, page) in LINKS {
        assert_eq!(found(&format!("{page}{FRAGMENT}")), Some(posted.clone()));
    }
    for unmarked in [
        "https://example.org/r".to_owned(),
        format!("https://example.org/r{}", FRAGMENT.replace("a5", "a4")),
        format!(
            "https://example.org/r{}",
            FRAGMENT.replace("herald", "other")
        ),
    ] {
        assert_eq!(found(&unmarked), None, "{unmarked}");
    }
}
