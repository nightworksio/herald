//! The buttons a Discord post carries: subscribe, and one for each offer.

use herald_core::{Announcement, Entry, Step};
use herald_dest_discord::{Credential, Discord, RouteOptions, Subscribe};
use herald_testing::sample;
use lunarlight_secret::Secret;
use serde_json::Value;

const ROLE: &str = "1566190000000000001";

fn posted(subscribe: Option<Subscribe>, announcement: &Announcement) -> Value {
    let discord = Discord::new(
        Credential::Bot(Secret::named("HERALD_DISCORD_TOKEN", "test-token")),
        RouteOptions {
            channel: Some("100".to_owned()),
            forum: false,
            subscribe,
            viewers: Vec::new(),
        },
        None,
    );
    let request = discord
        .request(
            &Step::Post,
            announcement,
            &sample::delivery(ROLE),
            &Entry::new(announcement.key),
        )
        .unwrap();
    serde_json::from_slice(&request.body).unwrap()
}

fn subscribing(button: bool) -> Subscribe {
    Subscribe {
        role: ROLE.to_owned(),
        button,
    }
}

#[test]
fn an_announcement_carries_a_subscribe_button_where_its_route_offers_one() {
    let announcement = sample::announcement();
    let body = posted(Some(subscribing(true)), &announcement);
    let buttons = body["components"][0]["components"].as_array().unwrap();
    let subscribe = buttons.last().unwrap();
    assert_eq!(subscribe["custom_id"], "herald:subscribe:php-mutation-gate");
    assert_eq!(subscribe["style"], 2);
    assert_eq!(subscribe["label"], "Subscribe");
    for quiet in [Some(subscribing(false)), None] {
        let body = posted(quiet, &announcement);
        let buttons = body["components"][0]["components"].as_array().unwrap();
        assert!(
            buttons
                .iter()
                .all(|button| button.get("custom_id").is_none())
        );
    }
    let long = Announcement {
        project: "p".repeat(90),
        buttons: Vec::new(),
        ..announcement
    };
    assert_eq!(
        posted(Some(subscribing(true)), &long).get("components"),
        None
    );
}
#[test]
fn an_announcement_carries_a_primary_button_for_each_offer() {
    let offered = herald_core::Offered {
        verb: herald_core::Verb::Review,
        id: herald_core::OfferId::drawn([1; herald_core::OFFER_BYTES]),
        snoozes: None,
    };
    let mut announcement = sample::announcement();
    announcement.acts = Some(herald_core::Acts {
        target: herald_core::Target {
            host: "github.com".to_owned(),
            repository: "o/r".to_owned(),
            number: 1,
            head: None,
            page: "https://github.com/o/r/pull/1/files".to_owned(),
            source: None,
            rule: None,
            job: None,
        },
        offered: vec![offered.clone()],
        lasts: herald_core::OFFER_LASTS,
        confirm: herald_core::Confirm::SignIn,
    });
    let body = posted(None, &announcement);
    let acting = body["components"][0]["components"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(
        acting,
        serde_json::json!({ "type": 2, "style": 1, "label": "Review", "custom_id": offered.button() })
    );
}
