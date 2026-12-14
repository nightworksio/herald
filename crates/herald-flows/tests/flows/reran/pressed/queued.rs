//! A Queue or Dequeue press: the presser signed in, their role read
//! against the least role of the repository's queues whose gesture is a
//! chat gesture, the head checked to be the post's, and the chat gesture
//! recorded for the merge queue to take; nothing written on the forge
//! (ADR-0098 decision 6).

use herald_core::merging::{ChatKey, ChatMark, ChatMarks};

use super::*;

const QUEUE: &str = "[merge_queues.main]\nsource = \"open\"\nbranch = \"main\"\nenter = { chat = true }\nleast = \"maintain\"\n";

/// The config of [`config`], with a queue taking chat gestures where
/// `queued`, known as `login`.
fn queued_config(login: &str, queued: bool) -> Config {
    let mut text = config_text(login);
    if queued {
        text.push_str(QUEUE);
    }
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

/// The offer of a post's button of `verb` on `o/open#1` at `h1`.
fn queuing(verb: Verb) -> Offer {
    Offer {
        verb,
        target: Target {
            job: None,
            rule: None,
            ..offer(Confirm::SignIn).target
        },
        ..offer(Confirm::SignIn)
    }
}

fn press_of(verb: Verb, stage: Stage) -> Pressed {
    let mut pressed = pressed(stage);
    pressed.button.verb = verb;
    pressed
}

fn key() -> ChatKey {
    ChatKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/open".to_owned(),
    }
}

fn marks(store: &Failing) -> Option<ChatMarks> {
    pollster::block_on(store.inner.chat_marks(&key()))
        .unwrap()
        .map(|kept| kept.value)
}

/// What the presser may do on `o/open`, and `o/open#1` as the forge reads
/// it now, at `head`, by `author`.
fn read_as(permissions: &serde_json::Value, (head, author): (&str, &str)) -> Answers {
    vec![
        (
            REPOSITORY,
            200,
            json!({ "permissions": permissions }).to_string(),
        ),
        (
            crate::reran::PULL,
            200,
            json!({ "state": "open", "head": { "sha": head }, "user": { "login": author } })
                .to_string(),
        ),
    ]
}

fn maintainer() -> serde_json::Value {
    json!({ "maintain": true, "push": true })
}

/// `verb`'s press on `store`, signed in under `config`, its Done press
/// answered with the token and `after`.
fn pressed_through(config: &Config, store: &Failing, verb: Verb, after: Answers) -> Answer {
    let started = answered(
        (config, store),
        &scripted(&[device()]),
        (&press_of(verb, Stage::Pressed), NOON),
        true,
    );
    assert!(started.button.is_some(), "{started:?}");
    answered(
        (config, store),
        &scripted(&[token(), after]),
        (&press_of(verb, Stage::Done), NOON),
        true,
    )
}

#[test]
fn a_queue_press_by_a_maintainer_records_a_chat_gesture_on_the_post_s_head_and_a_dequeue_one_after()
{
    let config = queued_config("octocat", true);
    let store = held(&queuing(Verb::Queue));
    let answer = pressed_through(
        &config,
        &store,
        Verb::Queue,
        read_as(&maintainer(), ("h1", "author")),
    );
    assert_eq!(
        answer.said,
        "o\\/open#1 is queued: the merge queue takes it in at its next read."
    );
    let kept = marks(&store).unwrap();
    let mark = &kept.pulls[&1][0];
    assert_eq!(
        (mark.into, mark.by.as_str(), mark.at, mark.head.as_deref()),
        (true, "octocat", NOON, Some("h1"))
    );
    assert_eq!(
        (mark.destination.as_str(), mark.user.as_str()),
        ("team", ADA)
    );
    let dequeue = Offer {
        id: OfferId::drawn([5; OFFER_BYTES]),
        ..queuing(Verb::Dequeue)
    };
    pollster::block_on(store.inner.put_offer(&dequeue, None)).unwrap();
    let out = |stage| Pressed {
        button: OfferButton {
            id: dequeue.id.clone(),
            ..press_of(Verb::Dequeue, stage).button
        },
        ..press_of(Verb::Dequeue, stage)
    };
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&out(Stage::Pressed), NOON),
        true,
    );
    let answer = answered(
        (&config, &store),
        &scripted(&[
            token(),
            read_as(&json!({ "push": true }), ("h1", "octocat")),
        ]),
        (&out(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        "o\\/open#1 is dequeued: the merge queue takes it out at its next read."
    );
    let kept = marks(&store).unwrap();
    assert_eq!(kept.pulls[&1].len(), 2);
    assert!(!kept.queued(1));
    assert_eq!(kept.pulls[&1][1].head, None);
}

#[test]
fn a_queue_press_below_the_queue_s_role_on_a_moved_head_or_with_no_chat_queue_records_nothing() {
    let config = queued_config("octocat", true);
    let store = held(&queuing(Verb::Queue));
    let answer = pressed_through(
        &config,
        &store,
        Verb::Queue,
        read_as(&json!({ "push": true }), ("h1", "octocat")),
    );
    assert_eq!(
        answer.said,
        "Nothing was done: queuing a pull request asks for the maintain role on o\\/open\\, which you do not hold."
    );
    let store = held(&queuing(Verb::Queue));
    let answer = pressed_through(
        &config,
        &store,
        Verb::Queue,
        read_as(&maintainer(), ("h2", "author")),
    );
    assert!(answer.said.contains("moved to h2"), "{}", answer.said);
    let headless = Offer {
        target: Target {
            head: None,
            ..queuing(Verb::Queue).target
        },
        ..queuing(Verb::Queue)
    };
    let store = held(&headless);
    let answer = pressed_through(
        &config,
        &store,
        Verb::Queue,
        read_as(&maintainer(), ("h1", "author")),
    );
    assert!(answer.said.contains("names no head"), "{}", answer.said);
    let unqueued = queued_config("octocat", false);
    let store = held(&queuing(Verb::Queue));
    let answer = pressed_through(&unqueued, &store, Verb::Queue, Vec::new());
    assert!(
        answer.said.contains("no merge queue of this repository"),
        "{}",
        answer.said
    );
    assert_eq!(marks(&store), None);
}

#[test]
fn a_queue_press_on_a_pull_request_no_longer_open_records_nothing() {
    let config = queued_config("octocat", true);
    let store = held(&queuing(Verb::Queue));
    let mut closed = read_as(&maintainer(), ("h1", "author"));
    closed[1].2 = json!({ "state": "closed", "head": { "sha": "h1" } }).to_string();
    let answer = pressed_through(&config, &store, Verb::Queue, closed);
    assert_eq!(
        answer.said,
        "Nothing was done: the pull request is no longer open."
    );
    assert_eq!(marks(&store), None);
}

#[test]
fn a_dequeue_press_is_the_author_s_or_a_role_holder_s_and_needs_a_chat_gesture_standing() {
    let config = queued_config("octocat", true);
    let store = held(&queuing(Verb::Dequeue));
    let answer = pressed_through(
        &config,
        &store,
        Verb::Dequeue,
        read_as(&json!({ "push": true }), ("h1", "someone")),
    );
    assert!(
        answer.said.contains("and you are neither"),
        "{}",
        answer.said
    );
    let store = held(&queuing(Verb::Dequeue));
    let answer = pressed_through(
        &config,
        &store,
        Verb::Dequeue,
        read_as(&json!({ "push": true }), ("h1", "octocat")),
    );
    assert!(
        answer.said.contains("no chat gesture queues it"),
        "{}",
        answer.said
    );
    let store = held(&queuing(Verb::Queue));
    let mut standing = ChatMarks::new(key());
    standing.mark(
        1,
        ChatMark {
            id: 9,
            into: true,
            by: "ada".to_owned(),
            at: NOON,
            head: Some("h1".to_owned()),
            destination: "team".to_owned(),
            user: ADA.to_owned(),
        },
    );
    pollster::block_on(store.inner.put_chat_marks(&standing, None)).unwrap();
    let answer = pressed_through(
        &config,
        &store,
        Verb::Queue,
        read_as(&maintainer(), ("h1", "author")),
    );
    assert!(answer.said.contains("queued already"), "{}", answer.said);
}

#[test]
fn a_chat_gesture_that_cannot_be_read_written_or_drawn_is_not_recorded() {
    let config = queued_config("octocat", true);
    for (fault, said) in [
        (Fault::ReadsChats, "the chat gestures could not be read"),
        (Fault::WritesChats, "the chat gesture could not be written"),
        (Fault::ChatsConflict, "other presses kept writing"),
    ] {
        let store = held(&queuing(Verb::Queue));
        answered(
            (&config, &store),
            &scripted(&[device()]),
            (&press_of(Verb::Queue, Stage::Pressed), NOON),
            true,
        );
        let failing = Failing {
            fault,
            inner: store.inner,
            ..healthy()
        };
        let answer = answered(
            (&config, &failing),
            &scripted(&[token(), read_as(&maintainer(), ("h1", "author"))]),
            (&press_of(Verb::Queue, Stage::Done), NOON),
            true,
        );
        assert!(answer.said.contains(said), "{fault:?}: {}", answer.said);
    }
    let store = held(&queuing(Verb::Queue));
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&press_of(Verb::Queue, Stage::Pressed), NOON),
        true,
    );
    let answer = answered_by(
        (&config, &store),
        &scripted(&[token(), read_as(&maintainer(), ("h1", "author"))]),
        (&press_of(Verb::Queue, Stage::Done), NOON),
        (Some(secrets()), &Drawless),
    );
    assert!(
        answer.said.contains("drew no random bytes"),
        "{}",
        answer.said
    );
    assert_eq!(marks(&store), None);
}

/// A host that signs and seals as the fake one does and draws nothing.
pub(super) struct Drawless;

impl herald_ports::Signer for Drawless {
    async fn sign(
        &self,
        algorithm: herald_ports::Algorithm,
        key: &lunarlight_secret::Secret<String>,
        message: &[u8],
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.sign(algorithm, key, message).await
    }

    async fn public(
        &self,
        algorithm: herald_ports::Algorithm,
        key: &lunarlight_secret::Secret<String>,
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.public(algorithm, key).await
    }

    async fn seal(
        &self,
        key: &lunarlight_secret::Secret<String>,
        sealing: herald_ports::Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.seal(key, sealing, plain).await
    }

    async fn open(
        &self,
        key: &lunarlight_secret::Secret<String>,
        sealing: herald_ports::Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.open(key, sealing, sealed).await
    }
}

#[test]
fn a_post_offers_queue_and_dequeue_only_where_its_repository_has_a_chat_queue() {
    use herald_core::{Attribute, Kind};
    let text = |text: &str| Attribute::Text(text.to_owned());
    let nudge = ruled(
        Kind::NUDGE,
        &[
            ("stage", text("1d")),
            ("turn", text("review")),
            ("reason", text("waiting on review")),
            ("waited", text("1d")),
            ("spell", text("2026-10-30T11:00:00Z")),
            ("bot", Attribute::Flag(false)),
        ],
    );
    let act = r#"["queue", "review"]"#;
    let (labels, offer) = buttons(&routed(act, QUEUE), &nudge);
    assert_eq!(labels, ["Queue", "Dequeue", "Review"]);
    assert_eq!(
        (offer.verb, offer.target.source),
        (Verb::Queue, Some(SourceName::new("open")))
    );
    let labelled = QUEUE.replace("enter = { chat = true }\n", "");
    for extra in ["", labelled.as_str()] {
        assert_eq!(
            buttons(&routed(act, extra), &nudge).0,
            ["Review"],
            "{extra}"
        );
    }
}
