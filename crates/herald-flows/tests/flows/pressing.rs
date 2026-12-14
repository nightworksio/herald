//! A route's buttons that act: each post of a pull request carries a Review
//! button naming an offer kept once the post lands, and a press is answered
//! for the presser alone with the review page, or why it does nothing
//! (ADR-0098).

use std::collections::BTreeMap;

use herald_config::{Config, Uses, load};
use herald_core::{
    Attribute, DestinationName, Draft, Event, Kind, OFFER_LASTS, Offer, OfferButton, Origin, Place,
    Pressed, SourceName, Step, Visibility,
};
use herald_flows::{Answer, Outcome, Ports, announce, prepare, press};
use herald_ports::{Actions, Algorithm, CryptoError, Signer};
use herald_testing::{FakeClock, FakeSecrets, FakeSigner};
use lunarlight_secret::Secret;

use crate::harness::*;

const TEAM: &str = "T0123456789";
const CHANNEL: &str = "C0123456789";
const POSTED: &str = "1793448000.000100";
const ADA: &str = "U0ADA00000";

fn config(people: &str) -> Config {
    acting(r#""review""#, people)
}

/// A config whose route's `act` lists `act`, with `people`.
fn acting(act: &str, people: &str) -> Config {
    let text = format!(
        r#"version = 1
[store]
kind = "sqlite"
[destinations.team]
kind = "slack"
token = {{ secret = "HERALD_SLACK_TOKEN" }}
team = "{TEAM}"
[destinations.team.interactions]
signing = {{ secret = "HERALD_SLACK_SIGNING" }}
[sources.gate]
kind = "github"
repository = "acme/widget"
[[routes]]
id = "pulls"
sources = ["gate"]
destination = "team"
template = "t"
channel = "{CHANNEL}"
act = [{act}]
[templates.t]
title = "{{{{ event.title }}}}"
body = "{{{{ event.body }}}}"
{people}
"#
    );
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn secrets() -> FakeSecrets {
    FakeSecrets::default()
        .with("HERALD_SLACK_TOKEN", "xoxb-t0ken")
        .with("HERALD_SLACK_SIGNING", "signing-secret")
}

fn pulled(links: bool) -> Event {
    let event = Event::normalise(Draft {
        identity: "github.com/acme/widget/pull/7".to_owned(),
        kind: Kind::PULL_REQUEST,
        project: "widget".to_owned(),
        attributes: BTreeMap::from([
            ("action".to_owned(), Attribute::Text("opened".to_owned())),
            ("number".to_owned(), Attribute::Number(7.into())),
            ("commit".to_owned(), Attribute::Text("abc123".to_owned())),
        ]),
        title: "Widgets".to_owned(),
        body: "More widgets".to_owned(),
        links: if links {
            BTreeMap::from([(
                "pull".to_owned(),
                "https://github.com/acme/widget/pull/7".to_owned(),
            )])
        } else {
            BTreeMap::new()
        },
        occurred: NOON,
    })
    .unwrap();
    event.from_origin(Origin {
        forge: "github".to_owned(),
        host: "github.com".to_owned(),
        owner: "acme".to_owned(),
        repository: "acme/widget".to_owned(),
        id: "1".to_owned(),
        topics: Vec::new(),
        properties: BTreeMap::new(),
        visibility: Visibility::Public,
        areas: None,
        source: None,
    })
}

fn posted() -> Script {
    Script::answering(&[
        (
            "/api/chat.postMessage",
            200,
            &format!(r#"{{"ok":true,"channel":"{CHANNEL}","ts":"{POSTED}"}}"#),
        ),
        (
            &format!("/api/chat.getPermalink?channel={CHANNEL}&message_ts={POSTED}&team_id={TEAM}"),
            200,
            r#"{"ok":true,"permalink":"https://team.slack.com/archives/C0123456789/p1793448000000100"}"#,
        ),
    ])
}

fn announced(config: &Config, store: &Failing, script: &Script, event: &Event) -> Outcome {
    announced_by(&FakeSigner, config, store, script, event)
}

fn announced_by<G: Signer>(
    signer: &G,
    config: &Config,
    store: &Failing,
    script: &Script,
    event: &Event,
) -> Outcome {
    let prepared =
        pollster::block_on(prepare(config, &secrets(), &FakeSigner, Uses::Polls)).unwrap();
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        recorded: None,
        store,
        clock: &FakeClock::at(NOON),
        signer,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    let announced = pollster::block_on(announce(
        config,
        &connected,
        &ports,
        &SourceName::new("gate"),
        event,
        "r1",
    ));
    outcome(&announced).clone()
}

/// The offer the one post `script` saw names, as its Review button gives it.
fn offered(script: &Script) -> OfferButton {
    let content: serde_json::Value = serde_json::from_slice(&script.bodies()[0]).unwrap();
    let blocks = content["blocks"].as_array().unwrap();
    let button = &blocks.last().unwrap()["elements"][0];
    assert_eq!(button["text"]["text"], "Review");
    OfferButton::pressed(button["action_id"].as_str().unwrap()).unwrap()
}

fn kept(store: &Failing, offered: &OfferButton) -> Option<Offer> {
    pollster::block_on(store.inner.offer(&offered.id))
        .unwrap()
        .map(|kept| kept.value)
}

#[test]
fn a_post_of_a_pull_request_carries_a_review_button_whose_offer_is_kept_once_it_lands() {
    let (store, script) = (healthy(), posted());
    assert_eq!(
        announced(&config(""), &store, &script, &pulled(true)),
        Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    let offered = offered(&script);
    let offer = kept(&store, &offered).unwrap();
    assert_eq!(
        (
            offer.destination.as_str(),
            offer.workspace.as_str(),
            offer.channel.as_str(),
            offer.message.as_str(),
        ),
        ("team", TEAM, CHANNEL, POSTED)
    );
    assert_eq!(
        offer.target.page,
        "https://github.com/acme/widget/pull/7/files"
    );
    assert_eq!(offer.target.head.as_deref(), Some("abc123"));
    assert_eq!(offer.expires, NOON.checked_add(OFFER_LASTS).unwrap());
    assert_eq!(offer.pressed, None);
}

#[test]
fn an_event_naming_no_pull_request_is_posted_with_no_button_that_acts() {
    let (store, script) = (healthy(), posted());
    announced(&config(""), &store, &script, &pulled(false));
    let content: serde_json::Value = serde_json::from_slice(&script.bodies()[0]).unwrap();
    assert!(!content.to_string().contains("herald:review:"), "{content}");
}

#[test]
fn a_route_whose_acts_offer_nothing_on_the_event_posts_no_button() {
    let (store, script) = (healthy(), posted());
    let config = acting(r#""rerun", "snooze""#, "");
    assert_eq!(
        announced(&config, &store, &script, &pulled(true)),
        Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    let content: serde_json::Value = serde_json::from_slice(&script.bodies()[0]).unwrap();
    assert!(!content.to_string().contains("herald:"), "{content}");
}

#[test]
fn a_post_whose_offer_cannot_be_kept_stops_saying_so() {
    let store = Failing {
        fault: Fault::WritesActions,
        ..healthy()
    };
    let stopped = announced(&config(""), &store, &posted(), &pulled(true));
    assert!(
        matches!(
            &stopped,
            Outcome::Stopped {
                reason: herald_flows::Stop::Store(_),
                ..
            }
        ),
        "{stopped:?}"
    );
    let conflicting = Failing {
        fault: Fault::ActionsConflict,
        ..healthy()
    };
    let stopped = announced(&config(""), &conflicting, &posted(), &pulled(true));
    assert!(
        matches!(&stopped, Outcome::Stopped { reason: herald_flows::Stop::Offer(why), .. } if why == "another offer of the same id was kept first"),
        "{stopped:?}"
    );
}

/// A host that signs as the fake one does and draws no random bytes.
struct Drawless;

impl Signer for Drawless {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: &Secret<String>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        FakeSigner.sign(algorithm, key, message).await
    }

    async fn public(
        &self,
        algorithm: Algorithm,
        key: &Secret<String>,
    ) -> Result<Vec<u8>, CryptoError> {
        FakeSigner.public(algorithm, key).await
    }
}

fn offer_stop(outcome: &Outcome) -> Option<&str> {
    match outcome {
        Outcome::Stopped {
            reason: herald_flows::Stop::Offer(why),
            ..
        } => Some(why),
        _ => None,
    }
}

#[test]
fn a_post_stops_where_the_host_draws_no_offer_id_or_the_store_keeps_no_offer() {
    let drawn = announced_by(&Drawless, &config(""), &healthy(), &posted(), &pulled(true));
    assert_eq!(
        offer_stop(&drawn),
        Some("the host drew no random bytes for an offer's id"),
        "{drawn:?}"
    );
    let unkept = Failing {
        fault: Fault::KeepsNoActions,
        ..healthy()
    };
    let stopped = announced(&config(""), &unkept, &posted(), &pulled(true));
    assert_eq!(
        offer_stop(&stopped),
        Some("the store keeps no offer a press could name"),
        "{stopped:?}"
    );
}

#[test]
fn a_press_on_a_store_keeping_no_offers_is_answered_as_unavailable() {
    let (_, pressed) = offer_held();
    let unkept = Failing {
        fault: Fault::KeepsNoActions,
        ..healthy()
    };
    let answer = pressing(&unkept, PEOPLE, &pressed, NOON);
    assert_eq!(
        answer.trouble.as_deref(),
        Some("the store keeps no offer a press could name")
    );
}

fn pressing(store: &Failing, people: &str, pressed: &Pressed, at: jiff::Timestamp) -> Answer {
    let config = config(people);
    let prepared =
        pollster::block_on(prepare(&config, &secrets(), &FakeSigner, Uses::Serves)).unwrap();
    let connected = prepared
        .connect(|_| Ok::<_, ()>(Script::default()))
        .unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        recorded: None,
        store,
        clock: &FakeClock::at(at),
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    pollster::block_on(press((&config, &connected, &ports), None, pressed))
}

/// A world holding one post's offer, and a press of it by Ada.
fn offer_held() -> (Failing, Pressed) {
    let (store, script) = (healthy(), posted());
    announced(&config(""), &store, &script, &pulled(true));
    let pressed = Pressed {
        destination: DestinationName::new("team"),
        workspace: Some(TEAM.to_owned()),
        place: Place::new(CHANNEL),
        message: POSTED.to_owned(),
        user: ADA.to_owned(),
        button: offered(&script),
    };
    (store, pressed)
}

const PEOPLE: &str =
    "[people.ada]\nchat = { team = \"U0ADA00000\" }\nforge = { \"github.com\" = \"ada\" }\n";

/// An offer id no offer of a test's store holds: each drawn by the fake
/// signer repeats one byte, and this repeats none.
fn unheld() -> herald_core::OfferId {
    herald_core::OfferId::drawn(std::array::from_fn(|index| {
        u8::try_from(index).unwrap_or_default()
    }))
}

fn told(said: &str) -> Answer {
    Answer {
        said: said.to_owned(),
        public: false,
        trouble: None,
        button: None,
    }
}

#[test]
fn a_named_person_s_press_is_answered_with_the_review_page_for_them_alone() {
    let (store, pressed) = offer_held();
    assert_eq!(
        pressing(&store, PEOPLE, &pressed, NOON),
        told("Review [acme\\/widget#7](https://github.com/acme/widget/pull/7/files) on its forge.")
    );
    assert_eq!(
        pressing(&store, PEOPLE, &pressed, NOON),
        pressing(&store, PEOPLE, &pressed, NOON)
    );
}

#[test]
fn a_press_by_someone_herald_does_not_know_on_the_forge_is_refused() {
    let (store, pressed) = offer_held();
    let unknown =
        told("herald does not know who you are on github\\.com; ask the operator to add you.");
    assert_eq!(pressing(&store, "", &pressed, NOON), unknown);
    let elsewhere =
        "[people.ada]\nchat = { team = \"U0ADA00000\" }\nforge = { \"gitlab.com\" = \"ada\" }\n";
    assert_eq!(pressing(&store, elsewhere, &pressed, NOON), unknown);
}

#[test]
fn a_press_outside_its_offer_s_bounds_does_nothing_and_says_why() {
    let (store, pressed) = offer_held();
    let ended = NOON.checked_add(OFFER_LASTS).unwrap();
    assert_eq!(
        pressing(&store, PEOPLE, &pressed, ended),
        told("This button does nothing now: the offer has ended.")
    );
    let moved = Pressed {
        message: "1793448000.000200".to_owned(),
        ..pressed.clone()
    };
    assert_eq!(
        pressing(&store, PEOPLE, &moved, NOON),
        told(
            "This button does nothing now: the button was pressed on another post than the one it was offered on."
        )
    );
    let unknown = Pressed {
        button: OfferButton {
            id: unheld(),
            ..pressed.button.clone()
        },
        ..pressed
    };
    assert_eq!(
        pressing(&store, PEOPLE, &unknown, NOON),
        told("This button does nothing now: herald keeps no offer for this button.")
    );
}

#[test]
fn a_press_whose_offer_cannot_be_read_is_answered_as_unavailable_with_why_for_the_log() {
    let (store, pressed) = offer_held();
    let failing = Failing {
        fault: Fault::ReadsActions,
        inner: store.inner,
        ..healthy()
    };
    let answer = pressing(&failing, PEOPLE, &pressed, NOON);
    assert_eq!(
        answer.said,
        "herald could not answer just now; try again later."
    );
    assert!(
        answer
            .trouble
            .as_deref()
            .is_some_and(|trouble| trouble.starts_with("its offer could not be read: ")),
        "{answer:?}"
    );
}

/// What `pressed`, pressed by a person `people` names, is kept as in the
/// activity record.
fn pressed_entry(store: &Failing, people: &str, pressed: &Pressed) -> herald_core::Happening {
    let config = config(people);
    let prepared =
        pollster::block_on(prepare(&config, &secrets(), &FakeSigner, Uses::Serves)).unwrap();
    let connected = prepared
        .connect(|_| Ok::<_, ()>(Script::default()))
        .unwrap();
    let missed = herald_flows::Missed::default();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        store,
        clock: &FakeClock::at(NOON),
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
        recorded: Some(herald_flows::Recorded {
            run: herald_core::RunKind::Server,
            entries: &herald_flows::Entries::default(),
            missed: &missed,
            refusing: &herald_flows::RefusalCounts::default(),
        }),
    };
    pollster::block_on(press((&config, &connected, &ports), None, pressed));
    pollster::block_on(herald_flows::entries_kept(&config, &ports));
    let mut days = pollster::block_on(herald_ports::Activity::activity_days(&store.inner)).unwrap();
    let day = days.pop().unwrap();
    assert_eq!(
        day.entries.last().unwrap().run,
        herald_core::RunKind::Server
    );
    day.entries.last().unwrap().did.clone()
}

#[test]
fn each_press_is_kept_with_the_pull_request_and_how_it_was_answered() {
    use herald_core::{Happening, OnPull, PressAnswer, Verb};
    let (store, pressed) = offer_held();
    let pull = OnPull {
        host: "github.com".to_owned(),
        repository: "acme/widget".to_owned(),
        number: 7,
        head: Some("abc123".to_owned()),
    };
    let entry = |login: Option<&str>, pull: Option<OnPull>, answer| Happening::Press {
        destination: "team".to_owned(),
        workspace: Some(TEAM.to_owned()),
        chat: ADA.to_owned(),
        verb: Verb::Review,
        login: login.map(str::to_owned),
        signed_in: None,
        job: None,
        pull,
        answer,
    };
    assert_eq!(
        pressed_entry(&store, PEOPLE, &pressed),
        entry(Some("ada"), Some(pull.clone()), PressAnswer::Given)
    );
    assert_eq!(
        pressed_entry(&store, "", &pressed),
        entry(None, Some(pull.clone()), PressAnswer::Unpeopled)
    );
    let moved = Pressed {
        message: "1793448000.000200".to_owned(),
        ..pressed.clone()
    };
    assert_eq!(
        pressed_entry(&store, PEOPLE, &moved),
        entry(None, Some(pull), PressAnswer::Post)
    );
    let unknown = Pressed {
        button: OfferButton {
            id: unheld(),
            ..pressed.button.clone()
        },
        ..pressed.clone()
    };
    assert_eq!(
        pressed_entry(&store, PEOPLE, &unknown),
        entry(None, None, PressAnswer::Unknown)
    );
    let unreadable = Failing {
        fault: Fault::ReadsActions,
        inner: store.inner,
        ..healthy()
    };
    assert_eq!(
        pressed_entry(&unreadable, PEOPLE, &pressed),
        entry(None, None, PressAnswer::Unavailable)
    );
}

#[test]
fn a_matrix_post_names_the_commands_that_press_it_and_keeps_each_offer_under_the_post_s_id() {
    let text = r#"version = 1
[store]
kind = "sqlite"
[destinations.room]
kind = "matrix"
homeserver = "https://matrix.example/"
token = { secret = "HERALD_MATRIX_TOKEN" }
[destinations.room.interactions]
via = "sync"
prefix = "!h"
[sources.gate]
kind = "github"
repository = "acme/widget"
[[routes]]
id = "pulls"
sources = ["gate"]
destination = "room"
template = "t"
room = "!room:matrix.example"
act = ["review"]
[templates.t]
title = "{{ event.title }}"
body = "{{ event.body }}"
"#;
    let config = crate::harness::loaded(text);
    let secrets = FakeSecrets::default().with("HERALD_MATRIX_TOKEN", "matrix-value");
    let prepared =
        pollster::block_on(prepare(&config, &secrets, &FakeSigner, Uses::Polls)).unwrap();
    let script = Script::answering(&[("", 200, r#"{"event_id":"$post"}"#)]);
    let connected = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let store = healthy();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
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
        &SourceName::new("gate"),
        &pulled(true),
        "r1",
    ));
    assert_eq!(
        outcome(&announced),
        &Outcome::Sent {
            steps: vec![Step::Post]
        }
    );
    let content: serde_json::Value = serde_json::from_slice(&script.bodies()[0]).unwrap();
    assert!(
        content["body"]
            .as_str()
            .unwrap()
            .ends_with("To act on it, reply to this post with !h review."),
        "{content}"
    );
    let destination = DestinationName::new("room");
    let id = herald_core::OfferId::of_post(
        (&destination, "!room:matrix.example", "$post"),
        herald_core::Verb::Review,
        None,
    );
    let offer = pollster::block_on(store.inner.offer(&id))
        .unwrap()
        .unwrap()
        .value;
    assert_eq!(
        (
            offer.workspace.as_str(),
            offer.channel.as_str(),
            offer.message.as_str()
        ),
        ("https://matrix.example", "!room:matrix.example", "$post")
    );
}
