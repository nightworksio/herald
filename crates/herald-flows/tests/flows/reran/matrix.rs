//! A Matrix post's Re-run pressed end to end: `!herald rerun` given as a
//! reply to the post signs its presser in, the answer in the post's thread
//! carries its Done, and `!herald done` given as a reply to that answer
//! re-runs the job for its presser alone (ADR-0098, ADR-0106).

use std::collections::BTreeMap;

use herald_config::{Config, Uses, load};
use herald_core::{Confirm, DestinationName, Offer, OfferId, PlannedJob, SourceName, Target, Verb};
use herald_flows::{Connected, Did, Inbound, Job, Ports, Presses, Serving, prepare, work};
use herald_ports::{Actions as _, Base};
use herald_records::MemoryKeyring;
use herald_testing::{FakeClock, FakeMacs, FakeSecrets, FakeVerifier};
use jiff::SignedDuration;
use serde_json::{Value, json};

use super::{CALL, REPOSITORY, checked, planned, scripted, signed_in};
use crate::boards::flaky;
use crate::harness::{Failing, NOON, Script, answer, healthy, keys_in};

const ROOM: &str = "!room:matrix.example";
const ANN: &str = "@ann:matrix.example";
const BOB: &str = "@bob:matrix.example";
const HERALD: &str = "@herald:matrix.example";

fn config() -> Config {
    let text = format!(
        r#"version = 1
[store]
kind = "sqlite"
[destinations.room]
kind = "matrix"
homeserver = "https://matrix.example"
token = {{ secret = "HERALD_MATRIX_TOKEN" }}
[destinations.room.interactions]
homeserver_token = {{ secret = "HERALD_MATRIX_HS" }}
appservice_token = {{ secret = "HERALD_MATRIX_AS" }}
[sources.open]
kind = "github"
repository = "o/open"
token = {{ secret = "HERALD_GITHUB_TOKEN" }}
write = {{ token = {{ secret = "HERALD_RERUN" }} }}
sign_in = {{ client_id = "Iv23liClient" }}
[views.kept]
sources = ["open"]
mode = "kept"
reconcile = "1d"
[rules.flaky]
view = "kept"
flaky = {{ rerun = true }}
every = "1h"
at = "00:00"
[people.ann]
chat = {{ room = "{ANN}" }}
forge = {{ "github.com" = "octocat" }}
[people.bob]
chat = {{ room = "{BOB}" }}
forge = {{ "github.com" = "bobcat" }}
"#
    );
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn secrets() -> FakeSecrets {
    super::secrets()
        .with("HERALD_MATRIX_TOKEN", "matrix-value")
        .with("HERALD_MATRIX_HS", "hs-value")
        .with("HERALD_MATRIX_AS", "as-value")
}

fn id() -> OfferId {
    OfferId::of_post(
        (&DestinationName::new("room"), ROOM, "$post"),
        Verb::Rerun,
        None,
    )
}

fn offer() -> Offer {
    Offer {
        id: id(),
        verb: Verb::Rerun,
        destination: DestinationName::new("room"),
        workspace: "https://matrix.example".to_owned(),
        channel: ROOM.to_owned(),
        message: "$post".to_owned(),
        target: Target {
            host: "github.com".to_owned(),
            repository: "o/open".to_owned(),
            number: 1,
            head: Some("h1".to_owned()),
            page: "https://github.com/o/open/pull/1/files".to_owned(),
            source: Some(SourceName::new("open")),
            rule: Some("flaky".to_owned()),
            job: Some(PlannedJob {
                run: "42".to_owned(),
                job: "420".to_owned(),
            }),
        },
        expires: NOON.checked_add(SignedDuration::from_hours(24)).unwrap(),
        confirm: Confirm::SignIn,
        snoozes: None,
        signing: BTreeMap::new(),
        handing: BTreeMap::new(),
        pressed: None,
        route: None,
    }
}

/// `body` pushed to herald in the transaction `transaction`, its work done
/// over `store` with every connection answered by `script`.
fn pushed(store: &Failing, script: &Script, transaction: &str, event: &Value) -> Did {
    pushed_with(&secrets(), (store, script), transaction, event)
}

/// As [`pushed`], with the secrets `held`.
fn pushed_with(
    held: &FakeSecrets,
    (store, script): (&Failing, &Script),
    transaction: &str,
    event: &Value,
) -> Did {
    let config = config();
    let prepared = pollster::block_on(prepare(&config, held, &FakeMacs, Uses::Serves)).unwrap();
    let connected: Connected<Script> = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let clock = FakeClock::at(NOON);
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store,
        clock: &clock,
        signer: &FakeMacs,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    let keyring = MemoryKeyring::new(8);
    let keys = keys_in(&keyring);
    let connect = |_: Base<'_>| Ok::<_, String>(script.clone());
    let reaching = Presses {
        secrets: held,
        connect: &connect,
    };
    let serving = Serving {
        config: &config,
        connected: &connected,
        ports: &ports,
        verifier: &FakeVerifier,
        public: script,
        keys: &keys,
        webhooks: connected.webhooks(),
        admission: herald_flows::Admission::Once,
        merging: None,
        pressing: Some(&reaching),
        served: None,
    };
    let body = json!({ "events": [event] }).to_string().into_bytes();
    let answered = pollster::block_on(answer(
        &serving,
        &Inbound {
            method: "PUT",
            path: &format!("/matrix/room/_matrix/app/v1/transactions/{transaction}"),
            query: None,
            headers: &[("Authorization", "Bearer hs-value")],
            body: &body,
            peer: None,
        },
    ));
    assert_eq!(answered.reply.status, 200);
    let Some(job @ Job::Press { .. }) = answered.job else {
        panic!("a press leaves its work: {:?}", answered.job);
    };
    pollster::block_on(work(&serving, job, "server")).did
}

fn given(sender: &str, body: &str, relates: &Value) -> Value {
    json!({
        "type": "m.room.message",
        "room_id": ROOM,
        "event_id": format!("${}", body.len()),
        "sender": sender,
        "content": { "msgtype": "m.text", "body": body, "m.relates_to": relates },
    })
}

fn sent() -> (&'static str, u16, String) {
    ("", 200, json!({ "event_id": "$sent" }).to_string())
}

/// herald's account, then its answer carrying the Done of the offer.
fn read_back() -> Vec<(&'static str, u16, String)> {
    let done = format!("herald:rerun:{}:done", id());
    vec![
        (
            "/account/whoami",
            200,
            json!({ "user_id": HERALD }).to_string(),
        ),
        (
            "/rooms/%21room%3Amatrix.example/event/%24answer",
            200,
            json!({ "type": "m.room.message", "event_id": "$answer", "sender": HERALD, "content": {
                "io.nightworks.herald.button": done,
                "m.relates_to": { "rel_type": "m.thread", "event_id": "$post" },
            } })
            .to_string(),
        ),
    ]
}

fn answered(did: &Did) -> (String, Result<(), String>) {
    let Did::Pressed(pressing) = did else {
        panic!("a press is answered: {did:?}");
    };
    (pressing.answer.said.clone(), pressing.sent.clone())
}

fn bodies(script: &Script) -> Vec<Value> {
    script
        .bodies()
        .iter()
        .filter_map(|body| serde_json::from_slice(body).ok())
        .filter(|body: &Value| body.get("msgtype").is_some())
        .collect()
}

#[test]
fn a_matrix_re_run_is_pressed_by_replies_and_finished_by_its_presser_alone() {
    let store = healthy();
    flaky(&store, "Change");
    pollster::block_on(store.inner.put_offer(&offer(), None)).unwrap();
    let in_thread = |replied: &str| {
        json!({ "rel_type": "m.thread", "event_id": "$post", "is_falling_back": false,
            "m.in_reply_to": { "event_id": replied } })
    };

    let device = signed_in().into_iter().take(1).collect::<Vec<_>>();
    let script = scripted(&[device, vec![sent(), sent()]]);
    let rerun = given(
        ANN,
        "!herald rerun",
        &json!({ "m.in_reply_to": { "event_id": "$post" } }),
    );
    let (said, delivered) = answered(&pushed(&store, &script, "t1", &rerun));
    assert!(
        said.contains("herald will re-run its failed job 420 once"),
        "{said}"
    );
    assert_eq!(delivered, Ok(()));
    let answers = bodies(&script);
    assert_eq!(answers.len(), 2);
    for body in &answers {
        assert_eq!(
            body["io.nightworks.herald.button"],
            json!(format!("herald:rerun:{}:done", id()))
        );
        assert_eq!(body["m.relates_to"]["rel_type"], "m.thread");
        assert_eq!(body["m.relates_to"]["event_id"], "$post");
    }
    assert_eq!(
        answers[1]["body"],
        "To press Done, reply to this message with !herald done."
    );
    let signing = pollster::block_on(store.inner.offer(&id()))
        .unwrap()
        .unwrap()
        .value
        .signing;
    assert_eq!(signing.keys().collect::<Vec<_>>(), [ANN]);

    let script = scripted(&[read_back(), vec![sent()]]);
    let theirs = given(BOB, "!herald done", &in_thread("$answer"));
    let (said, delivered) = answered(&pushed(&store, &script, "t2", &theirs));
    assert_eq!(
        said,
        "No sign-in of yours is in hand; press the post's button again."
    );
    assert_eq!(delivered, Ok(()));
    assert_eq!(bodies(&script)[0]["m.relates_to"]["event_id"], "$post");
    assert!(!script.seen().iter().any(|line| line.ends_with(CALL)));

    let script = scripted(&[
        read_back(),
        signed_in().into_iter().skip(2).collect(),
        vec![(
            REPOSITORY,
            200,
            json!({ "permissions": { "push": true } }).to_string(),
        )],
        planned(),
        checked("h1", 1),
        vec![(CALL, 201, String::new()), sent()],
    ]);
    let ours = given(ANN, "!herald done", &in_thread("$answer"));
    let (said, delivered) = answered(&pushed(&store, &script, "t3", &ours));
    assert_eq!(said, "The job 420 of o\\/open#1 is re-run.");
    assert_eq!(delivered, Ok(()));
    let done = pollster::block_on(store.inner.offer(&id()))
        .unwrap()
        .unwrap()
        .value;
    assert_eq!((done.pressed, done.signing.len()), (Some(NOON), 0));

    let script = scripted(&[vec![sent()]]);
    let unreplied = given(
        ANN,
        "!herald done",
        &json!({ "rel_type": "m.thread", "event_id": "$post" }),
    );
    let (said, _) = answered(&pushed(&store, &script, "t4", &unreplied));
    assert_eq!(
        said,
        "Nothing was done: give \\!herald done as a reply to herald\\'s answer."
    );
    let unread = Script::default();
    let (said, _) = answered(&pushed(&store, &unread, "t5", &ours));
    assert_eq!(
        said,
        "Nothing was done: herald could not read what your press names\\; try again later."
    );
}

#[test]
fn a_press_whose_token_no_request_carries_is_told_in_the_log_and_sends_nothing() {
    let script = Script::default();
    let held = secrets().with("HERALD_MATRIX_AS", "as-value\n");
    let done = given(
        ANN,
        "!herald done",
        &json!({ "m.in_reply_to": { "event_id": "$answer" } }),
    );
    let Did::Pressed(pressing) = pushed_with(&held, (&healthy(), &script), "t1", &done) else {
        panic!("a press is answered");
    };
    let refused = "Matrix: the credential is empty, or holds a character its header cannot carry as it is written";
    assert_eq!(
        pressing.answer.said,
        "Nothing was done: herald could not read what your press names\\; try again later."
    );
    assert_eq!(
        pressing.answer.trouble,
        Some(format!("what a press names could not be read: {refused}"))
    );
    assert_eq!(pressing.sent, Err(refused.to_owned()));
    assert_eq!(script.seen(), Vec::<String>::new());
}
