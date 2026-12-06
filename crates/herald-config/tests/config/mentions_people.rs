//! A route's `mentions.people`: the one person a text attribute of its
//! event names, mentioned by their id on its destination or mailed, each
//! mistake named by key (ADR-0115).

use std::collections::BTreeMap;

use herald_config::{Config, Unmentioned, load};
use herald_core::{DestinationName, Draft, Event, Kind};

const BASE: &str = r#"version = 1
[store]
kind = "sqlite"
[destinations.discord]
kind = "discord"
webhook = { secret = "HERALD_DISCORD_WEBHOOK" }
[destinations.mail]
kind = "email"
transport = "smtp"
from = "herald@example.org"
host = "smtp.example.org"
username = "herald"
password = { secret = "SMTP_PASSWORD" }
[destinations.fedi]
kind = "mastodon"
server = "https://mastodon.example"
token = { secret = "HERALD_MASTODON_TOKEN" }
[kinds.incident]
description = "An incident."
attributes = { recipient = { type = "text", required = true }, minutes = { type = "number" } }
[kinds.deploy]
description = "A deploy."
[templates.t]
title = "{{ event.title }}"
body = "{{ event.body }}"
[apps.console]
projects = ["euclid"]
[people.ada]
chat = { discord = "1423456789012345678", mail = "ada@example.org" }
[people.bob]
chat = { mail = "bob@example.org" }
"#;

fn routed(route: &str) -> String {
    format!(
        "{BASE}[[routes]]\nid = \"rota\"\nsources = [\"console\"]\ntemplate = \"t\"\nprivate = true\n{route}"
    )
}

fn read(text: &str) -> Result<Config, String> {
    load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .map_err(|errors| errors.to_string())
}

fn incident(recipient: Option<&str>) -> Event {
    let mut draft = Draft {
        identity: "app/console/1".to_owned(),
        kind: Kind::new("incident").unwrap(),
        project: "euclid".to_owned(),
        title: "Down".to_owned(),
        body: String::new(),
        links: BTreeMap::default(),
        attributes: BTreeMap::default(),
        occurred: "2026-12-05T10:00:00Z".parse().unwrap(),
    };
    if let Some(recipient) = recipient {
        draft.attributes.insert(
            "recipient".to_owned(),
            herald_core::Attribute::Text(recipient.to_owned()),
        );
    }
    Event::normalise(draft).unwrap()
}

#[test]
fn a_route_mentions_the_person_its_event_names_by_their_id_on_its_destination() {
    let config = read(&routed(
        "destination = \"discord\"\nkinds = [\"incident\"]\nmentions = { people = \"recipient\" }\n",
    ))
    .unwrap();
    let route = &config.routes[0].route;
    assert_eq!(route.delivery.mentions.people.as_deref(), Some("recipient"));
    let discord = DestinationName::new("discord");
    let mail = DestinationName::new("mail");
    let people = &config.people;
    assert_eq!(
        people.mentioned(&discord, (&incident(Some("ada")), "recipient")),
        Ok(("ada", "1423456789012345678"))
    );
    assert_eq!(
        people.mentioned(&mail, (&incident(Some("bob")), "recipient")),
        Ok(("bob", "bob@example.org"))
    );
    for (event, unmentioned) in [
        (incident(None), Unmentioned::Unnamed("recipient".to_owned())),
        (
            incident(Some("eve")),
            Unmentioned::Unknown("eve".to_owned()),
        ),
        (
            incident(Some("bob")),
            Unmentioned::Unreached {
                person: "bob".to_owned(),
                destination: discord.clone(),
            },
        ),
    ] {
        assert_eq!(
            people.mentioned(&discord, (&event, "recipient")),
            Err(unmentioned)
        );
    }
    assert_eq!(
        Unmentioned::Unknown("eve".to_owned()).to_string(),
        "the event names the person \"eve\", whom [people] does not name; name one of [people], or add [people.eve]"
    );
    assert_eq!(
        Unmentioned::Unreached {
            person: "bob".to_owned(),
            destination: discord
        }
        .to_string(),
        "the person \"bob\" has no id on the destination \"discord\"; add it under [people.bob] chat"
    );
    assert_eq!(
        Unmentioned::Unnamed("recipient".to_owned()).to_string(),
        "the event names no person in its attribute \"recipient\", which the route mentions one by; give it"
    );
    assert!(
        read(&routed(
            "destination = \"mail\"\nto = \"team@example.org\"\nkinds = [\"incident\"]\nmentions = { people = \"recipient\" }\n"
        ))
        .is_ok()
    );
}

#[test]
fn a_route_mentioning_a_person_it_cannot_is_refused_by_key() {
    for (route, key, said) in [
        (
            "destination = \"discord\"\nkinds = [\"incident\", \"deploy\"]\nmentions = { people = \"recipient\" }\n",
            "routes[0].mentions.people",
            "the route takes \"deploy\" events, which carry no text attribute \"recipient\"",
        ),
        (
            "destination = \"discord\"\nkinds = [\"incident\"]\nmentions = { people = \"minutes\" }\n",
            "routes[0].mentions.people",
            "which carry no text attribute \"minutes\"",
        ),
        (
            "destination = \"fedi\"\nkinds = [\"incident\"]\nmentions = { people = \"recipient\" }\n",
            "routes[0].mentions.people",
            "cannot do this as it is reached",
        ),
    ] {
        let errors = read(&routed(route)).unwrap_err();
        assert!(
            errors.contains(key) && errors.contains(said),
            "{route}: {errors}"
        );
    }
}

#[test]
fn a_person_is_named_on_a_destination_that_mentions_or_mails_them_as_it_names_people() {
    for (person, said) in [
        (
            "chat = { mail = \"not an address\" }",
            "a person is mailed at their address",
        ),
        (
            "chat = { discord = \"ada\" }",
            "a Discord user id is digits alone",
        ),
        (
            "chat = { fedi = \"@ada@mastodon.example\" }",
            "a mastodon destination names no one person in a post",
        ),
    ] {
        let text = BASE.replace(
            "[people.bob]\nchat = { mail = \"bob@example.org\" }\n",
            &format!("[people.bob]\n{person}\n"),
        );
        let errors = read(&text).unwrap_err();
        assert!(errors.contains(said), "{person}: {errors}");
    }
}

#[test]
fn a_route_whose_kinds_cannot_carry_its_mention_is_read_no_further() {
    let errors = read(&routed(
        "destination = \"discord\"\nkinds = [\"incident\", \"deploy\"]\nmentions = { people = \"recipient\" }\nmatch = { projects = [\"[\"] }\n",
    ))
    .unwrap_err();
    assert!(
        errors.contains("routes[0].mentions.people") && !errors.contains("routes[0].match"),
        "{errors}"
    );
}
