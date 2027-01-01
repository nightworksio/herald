//! A post's button pressed by a command given as a reply to the post, and
//! an answer's by a reply to herald's answer, read back from the homeserver
//! (ADR-0106).

use herald_core::{OFFER_BYTES, OfferId};
use lunarlight_http::Headers;

use super::*;

const ROOM: &str = "!room:matrix.example";

fn replying_to(body: &str, relates: Value) -> Value {
    let mut replied = message(body, "@ann:matrix.example");
    replied["content"]["m.relates_to"] = relates;
    replied
}

fn reply(event: &str) -> Value {
    json!({ "m.in_reply_to": { "event_id": event } })
}

fn in_thread(root: &str, replied: &str, falling_back: Option<bool>) -> Value {
    let mut relates = json!({
        "rel_type": "m.thread",
        "event_id": root,
        "m.in_reply_to": { "event_id": replied },
    });
    if let Some(falling_back) = falling_back {
        relates["is_falling_back"] = json!(falling_back);
    }
    relates
}

fn one(event: Value) -> (Pressed, Replying) {
    match heard(&[event]).as_slice() {
        [Heard::Pressed(pressed, replying)] => ((**pressed).clone(), replying.clone()),
        other => panic!("one press, not {other:?}"),
    }
}

fn offer(post: &str, verb: Verb, snoozes: Option<jiff::SignedDuration>) -> OfferButton {
    OfferButton {
        verb,
        id: OfferId::of_post((&destination(), ROOM, post), verb, snoozes),
        stage: Stage::Pressed,
    }
}

#[test]
fn a_command_given_as_a_reply_to_a_post_presses_the_offer_its_post_and_verb_name() {
    let (pressed, replying) = one(replying_to("!herald rerun", reply("$post")));
    assert_eq!(
        pressed,
        Pressed {
            destination: destination(),
            workspace: Some("https://matrix.example".to_owned()),
            place: Place::new(ROOM),
            message: "$post".to_owned(),
            user: "@ann:matrix.example".to_owned(),
            button: offer("$post", Verb::Rerun, None),
        }
    );
    assert_eq!(
        replying,
        Replying {
            room: ROOM.to_owned(),
            event: "$command".to_owned(),
            thread: Some("$post".to_owned()),
            named: Named::Carried,
        }
    );
    for (word, verb) in [
        ("queue", Verb::Queue),
        ("dequeue", Verb::Dequeue),
        ("review", Verb::Review),
    ] {
        let (pressed, _) = one(replying_to(&format!("!herald {word}"), reply("$post")));
        assert_eq!(pressed.button, offer("$post", verb, None), "{word}");
    }
    let (snoozed, _) = one(replying_to("!herald snooze 1d", reply("$post")));
    assert_eq!(
        snoozed.button,
        offer(
            "$post",
            Verb::Snooze,
            Some(jiff::SignedDuration::from_hours(24))
        )
    );
}

#[test]
fn a_command_in_a_post_s_thread_names_the_post_whatever_it_replies_to() {
    for falling_back in [None, Some(true), Some(false)] {
        let (pressed, replying) = one(replying_to(
            "!herald rerun",
            in_thread("$post", "$latest", falling_back),
        ));
        assert_eq!(
            (pressed.message.as_str(), replying.thread.as_deref()),
            ("$post", Some("$post")),
            "{falling_back:?}"
        );
        assert_eq!(pressed.button, offer("$post", Verb::Rerun, None));
    }
}

#[test]
fn a_command_that_names_no_post_or_no_sound_length_is_passed_over() {
    let events = [
        message("!herald rerun", "@ann:matrix.example"),
        replying_to("!herald rerun now", reply("$post")),
        replying_to("!herald snooze", reply("$post")),
        replying_to("!herald snooze soon", reply("$post")),
        replying_to("!herald snooze 1d 7d", reply("$post")),
        replying_to("!herald done now", reply("$answer")),
        replying_to(
            "!herald rerun",
            json!({ "rel_type": "m.annotation", "event_id": "$post" }),
        ),
    ];
    assert_eq!(heard(&events), []);
}

#[test]
fn a_done_or_a_confirm_names_the_answer_it_truly_replies_to() {
    let (pressed, replying) = one(replying_to("!herald done", reply("$answer")));
    assert_eq!(pressed.button.stage, Stage::Done);
    assert_eq!(
        (pressed.message.as_str(), pressed.workspace.as_deref()),
        ("$command", Some("https://matrix.example"))
    );
    assert_eq!(
        replying,
        Replying {
            room: ROOM.to_owned(),
            event: "$command".to_owned(),
            thread: None,
            named: named("$answer").named,
        }
    );
    let (confirmed, _) = one(replying_to("!herald confirm", reply("$answer")));
    assert_eq!(confirmed.button.stage, Stage::Confirmed);
    for falling_back in [None, Some(false)] {
        let (pressed, replying) = one(replying_to(
            "!herald done",
            in_thread("$post", "$answer", falling_back),
        ));
        assert_eq!(
            (
                pressed.message.as_str(),
                replying.thread.as_deref(),
                replying.named
            ),
            ("$post", Some("$post"), named("$answer").named),
            "{falling_back:?}"
        );
    }
    let (_, fallen) = one(replying_to(
        "!herald done",
        in_thread("$post", "$answer", Some(true)),
    ));
    assert_eq!(fallen.named, Named::Unreplied);
    let mut unthreaded = reply("$answer");
    unthreaded["is_falling_back"] = json!(true);
    let (_, replied) = one(replying_to("!herald done", unthreaded));
    assert_eq!(replied.named, named("$answer").named);
    for answer in ["..", "answer", "$an\"swer"] {
        let (_, unnamed) = one(replying_to("!herald done", reply(answer)));
        assert_eq!(unnamed.named, Named::Unreplied, "{answer}");
    }
    let (_, unreplied) = one(message("!herald done", "@ann:matrix.example"));
    assert_eq!(unreplied.named, Named::Unreplied);
}

fn named(answer: &str) -> Replying {
    Replying {
        room: ROOM.to_owned(),
        event: "$command".to_owned(),
        thread: None,
        named: Named::Answer(
            Pressing::kept(
                &Reply::kept(ROOM, "$command", None).unwrap(),
                answer,
                "@ann:matrix.example",
            )
            .unwrap(),
        ),
    }
}

#[test]
fn a_reply_to_an_answer_is_read_by_herald_s_account_and_the_answer_s_event() {
    let reads = interacting("").press_reads(&named("$an/swer")).unwrap();
    let urls: Vec<String> = reads
        .iter()
        .map(|read| read.url.expose().to_string())
        .collect();
    assert_eq!(
        urls,
        [
            "https://matrix.example/_matrix/client/v3/account/whoami",
            "https://matrix.example/_matrix/client/v3/rooms/%21room%3Amatrix.example/event/%24an%2Fswer",
        ]
    );
    assert!(reads.iter().all(|read| read.method == Method::Get));
    let header = reads[1]
        .headers
        .iter()
        .find(|(name, _)| name == "Authorization")
        .map(|(_, value)| value.expose().to_string());
    assert_eq!(header.as_deref(), Some("Bearer as-token"));
    for replying in [
        Replying {
            named: Named::Carried,
            ..named("$answer")
        },
        Replying {
            named: Named::Unreplied,
            ..named("$answer")
        },
    ] {
        assert_eq!(
            interacting("").press_reads(&replying),
            Ok(Vec::new()),
            "{replying:?}"
        );
    }
    let roomless = Replying {
        room: "..".to_owned(),
        ..named("$answer")
    };
    assert_eq!(
        interacting("").press_reads(&roomless),
        Err("Matrix: the channel, the room or the topic is not one the vendor names".to_owned())
    );
}

fn answer(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string().into_bytes())
}

fn herald() -> Response {
    answer(200, &json!({ "user_id": "@herald:matrix.example" }))
}

fn done_id() -> String {
    format!("herald:rerun:{}:done", OfferId::drawn([3; OFFER_BYTES]))
}

fn herald_s(button: &str, relates: &Value) -> Response {
    answer(
        200,
        &json!({
            "type": "m.room.message",
            "room_id": ROOM,
            "event_id": "$answer",
            "sender": "@herald:matrix.example",
            "content": { "io.nightworks.herald.button": button, "m.relates_to": relates },
        }),
    )
}

fn done() -> Pressed {
    let (pressed, _) = one(replying_to("!herald done", reply("$answer")));
    pressed
}

#[test]
fn a_reply_to_herald_s_answer_presses_its_button_in_the_post_s_thread() {
    let read = interacting("").press_read(
        done(),
        named("$answer"),
        &[
            herald(),
            herald_s(&done_id(), &in_thread("$post", "$command", Some(false))),
        ],
    );
    let (pressed, replying) = read.unwrap();
    assert_eq!(pressed.button, OfferButton::pressed(&done_id()).unwrap());
    assert_eq!(
        (pressed.user.as_str(), pressed.place.clone()),
        ("@ann:matrix.example", Place::new(ROOM))
    );
    assert_eq!(
        replying,
        Replying {
            thread: Some("$post".to_owned()),
            named: Named::Carried,
            ..named("$answer")
        }
    );
    let (_, unthreaded) = interacting("")
        .press_read(
            done(),
            named("$answer"),
            &[herald(), herald_s(&done_id(), &reply("$command"))],
        )
        .unwrap();
    assert_eq!(unthreaded.thread.as_deref(), Some("$answer"));
    let carried = Replying {
        named: Named::Carried,
        ..named("$answer")
    };
    assert_eq!(
        interacting("").press_read(done(), carried.clone(), &[]),
        Ok((done(), carried))
    );
}

#[test]
fn a_reply_to_anything_but_herald_s_answer_of_its_stage_presses_nothing() {
    let read = |replying: Replying, answers: &[Response]| {
        interacting(r#", "prefix": "!h""#)
            .press_read(done(), replying, answers)
            .unwrap_err()
    };
    let unreplied = Replying {
        named: Named::Unreplied,
        ..named("$answer")
    };
    assert_eq!(
        read(unreplied, &[]),
        "give !h done as a reply to herald's answer"
    );
    assert_eq!(
        read(named("$answer"), &[herald()]),
        "!h done could not be read through"
    );
    let unnamed = "the homeserver did not say which account the token is";
    let threaded = in_thread("$post", "$command", None);
    let ours = herald_s(&done_id(), &threaded);
    for account in [answer(401, &json!({})), answer(200, &json!({}))] {
        assert_eq!(read(named("$answer"), &[account, ours.clone()]), unnamed);
    }
    assert_eq!(
        read(
            named("$answer"),
            &[
                herald(),
                answer(404, &json!({ "errcode": "M_NOT_FOUND", "error": "gone" }))
            ]
        ),
        "the message !h done replies to cannot be read: M_NOT_FOUND gone"
    );
    let not_ours = "!h done replies to a message that is not herald's answer";
    let mut theirs = json!({
        "type": "m.room.message",
        "room_id": ROOM,
        "event_id": "$answer",
        "sender": "@herald:elsewhere.example",
        "content": { "io.nightworks.herald.button": done_id() },
    });
    assert_eq!(
        read(named("$answer"), &[herald(), answer(200, &theirs)]),
        not_ours
    );
    theirs["sender"] = json!("@herald:matrix.example");
    theirs["content"] = json!({ "io.nightworks.herald.button": "herald:rerun" });
    assert_eq!(
        read(named("$answer"), &[herald(), answer(200, &theirs)]),
        not_ours
    );
    theirs["content"] = json!({});
    assert_eq!(
        read(named("$answer"), &[herald(), answer(200, &theirs)]),
        not_ours
    );
    theirs["content"] = json!({ "io.nightworks.herald.button": done_id() });
    for (field, other) in [
        ("type", "m.room.encrypted"),
        ("event_id", "$other"),
        ("room_id", "!other:matrix.example"),
    ] {
        let mut another = theirs.clone();
        another[field] = json!(other);
        assert_eq!(
            read(named("$answer"), &[herald(), answer(200, &another)]),
            not_ours,
            "{field}"
        );
    }
    let confirm = format!("herald:rerun:{}:confirm", OfferId::drawn([3; OFFER_BYTES]));
    assert_eq!(
        read(named("$answer"), &[herald(), herald_s(&confirm, &threaded)]),
        "the answer !h done replies to is pressed with !h confirm"
    );
}

#[test]
fn an_answer_carrying_a_button_carries_its_id_and_says_how_to_reply_to_it() {
    let replying = Replying {
        thread: Some("$post".to_owned()),
        named: Named::Carried,
        ..named("$answer")
    };
    let parts = [Text::from_parts("Sign in".to_owned(), None)];
    let button = AnswerButton {
        id: done_id(),
        label: "Done".to_owned(),
    };
    let answered = interacting("")
        .answered_with(&replying, &parts, &button)
        .unwrap();
    let bodies: Vec<Value> = answered
        .iter()
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect();
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[0]["body"], "Sign in");
    assert_eq!(
        bodies[1]["body"],
        "To press Done, reply to this message with !herald done."
    );
    for body in &bodies {
        assert_eq!(body["io.nightworks.herald.button"], json!(done_id()));
        assert_eq!(
            body["m.relates_to"],
            json!({
                "rel_type": "m.thread",
                "event_id": "$post",
                "is_falling_back": false,
                "m.in_reply_to": { "event_id": "$command" },
            })
        );
    }
    let confirm = AnswerButton {
        id: format!("herald:rerun:{}:confirm", OfferId::drawn([3; OFFER_BYTES])),
        label: "Go".to_owned(),
    };
    let confirming = interacting(r#", "prefix": "!h""#)
        .answered_with(&replying, &parts, &confirm)
        .unwrap();
    let last: Value = serde_json::from_slice(&confirming[1].body).unwrap();
    assert_eq!(
        last["body"],
        "To press Go, reply to this message with !h confirm."
    );
    let pressing = AnswerButton {
        id: format!("herald:rerun:{}", OfferId::drawn([3; OFFER_BYTES])),
        label: "Re-run".to_owned(),
    };
    assert_eq!(
        interacting("")
            .answered_with(&replying, &parts, &pressing)
            .unwrap()
            .len(),
        1
    );
    let plain = interacting("").answered(&replying, &parts, false).unwrap();
    let content: Value = serde_json::from_slice(&plain[0].body).unwrap();
    assert_eq!(content.get("io.nightworks.herald.button"), None);
}
