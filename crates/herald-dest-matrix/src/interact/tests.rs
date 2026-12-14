use herald_core::{Command, Replies};

use super::*;

fn interactions(extra: &str) -> Interactions {
    serde_json::from_str(&format!(
        r#"{{"homeserver_token": {{"secret": "HS"}}, "appservice_token": {{"secret": "AS"}}{extra}}}"#
    ))
    .unwrap()
}

fn interacting(extra: &str) -> Interacting {
    Interacting::new(
        "https://matrix.example/",
        interactions(extra),
        Secret::named("HERALD_MATRIX_AS", "as-token"),
    )
}

fn destination() -> DestinationName {
    DestinationName::new("matrix")
}

fn message(body: &str, sender: &str) -> Value {
    json!({
        "type": "m.room.message",
        "room_id": "!room:matrix.example",
        "event_id": "$command",
        "sender": sender,
        "content": { "msgtype": "m.text", "body": body },
    })
}

fn heard(events: &[Value]) -> Vec<Heard> {
    interacting("")
        .transaction(
            &destination(),
            json!({ "events": events }).to_string().as_bytes(),
        )
        .unwrap()
}

fn pushed(events: &[Value]) -> Vec<(Asked, Replying)> {
    heard(events)
        .into_iter()
        .map(|heard| match heard {
            Heard::Asked(asked, replying) => (asked, replying),
            Heard::Pressed(pressed, _) => panic!("a command, not {pressed:?}"),
        })
        .collect()
}

#[test]
fn a_command_in_a_transaction_is_read_with_its_project_and_share() {
    let asked = pushed(&[message(
        "!herald latest herald share",
        "@ann:matrix.example",
    )]);
    assert_eq!(
        asked,
        [(
            Asked {
                destination: destination(),
                place: Place::new("!room:matrix.example"),
                user: "@ann:matrix.example".to_owned(),
                command: Command::Latest,
                project: Some("herald".to_owned()),
                share: true,
                toggles: false,
                member: None,
            },
            Replying {
                room: "!room:matrix.example".to_owned(),
                event: "$command".to_owned(),
                thread: None,
                named: Named::Carried,
            }
        )]
    );
    let mut threaded = message("!herald latest", "@ann:x");
    threaded["content"]["m.relates_to"] = json!({ "rel_type": "m.thread", "event_id": "$root" });
    let mut replied = message("!herald latest", "@ann:x");
    replied["content"]["m.relates_to"] = json!({ "m.in_reply_to": { "event_id": "$other" } });
    let threads: Vec<Option<String>> = pushed(&[threaded, replied])
        .into_iter()
        .map(|(_, replying)| replying.thread)
        .collect();
    assert_eq!(threads, [Some("$root".to_owned()), None]);
    let plain = pushed(&[message("!herald Subscribe", "@ann:x")]);
    assert_eq!(
        (
            plain[0].0.command,
            plain[0].0.project.clone(),
            plain[0].0.share
        ),
        (Command::Subscribe, None, false)
    );
    let shared = pushed(&[message("!herald changelog share", "@ann:x")]);
    assert_eq!(
        (shared[0].0.project.clone(), shared[0].0.share),
        (None, true)
    );
    let named = pushed(&[message("!herald latest gate", "@ann:x")]);
    assert_eq!(
        (named[0].0.project.as_deref(), named[0].0.share),
        (Some("gate"), false)
    );
}

#[test]
fn messages_that_are_not_commands_to_herald_are_passed_over() {
    let mut notice = message("!herald latest", "@ann:x");
    notice["content"]["msgtype"] = json!("m.notice");
    let mut state = message("!herald latest", "@ann:x");
    state["type"] = json!("m.room.member");
    let mut roomless = message("!herald latest", "@ann:x");
    roomless.as_object_mut().unwrap().remove("room_id");
    let mut idless = message("!herald latest", "@ann:x");
    idless.as_object_mut().unwrap().remove("event_id");
    let mut contentless = message("!herald latest", "@ann:x");
    contentless.as_object_mut().unwrap().remove("content");
    let mut unnamed_room = message("!herald latest", "@ann:x");
    unnamed_room["room_id"] = json!("!");
    let mut aliased = message("!herald latest", "@ann:x");
    aliased["room_id"] = json!("#room:x");
    let events = [
        message("hello", "@ann:x"),
        message("!heraldlatest", "@ann:x"),
        message("!herald", "@ann:x"),
        message("!herald deploy", "@ann:x"),
        message("!herald latest a b", "@ann:x"),
        message("!herald latest", "@herald:matrix.example"),
        message("!herald latest", ""),
        message("!herald latest", "@"),
        message("!herald latest", "ann:x"),
        unnamed_room,
        aliased,
        notice,
        state,
        roomless,
        idless,
        contentless,
    ];
    assert_eq!(pushed(&events), []);
}

#[test]
fn a_body_that_is_no_transaction_is_unread() {
    assert_eq!(
        interacting("").transaction(&destination(), b"{}"),
        Err(UnreadTransaction::NotEvents)
    );
    assert_eq!(
        interacting("").transaction(&destination(), b"nope"),
        Err(UnreadTransaction::NotEvents)
    );
    assert_eq!(
        UnreadTransaction::NotEvents.to_string(),
        "the body is not a Matrix transaction or sync"
    );
}

#[test]
fn a_sync_s_commands_are_read_from_each_joined_room_with_where_the_next_starts() {
    let body = json!({
        "next_batch": "s2",
        "rooms": { "join": {
            "!a:x": { "timeline": { "events": [message("!herald latest", "@ann:x")] } },
            "!b:x": { "timeline": { "events": [message("hi", "@ann:x")] } },
            "!c:x": {},
        }},
    });
    let synced = interacting("")
        .synced(&destination(), body.to_string().as_bytes())
        .unwrap();
    assert_eq!(synced.next, "s2");
    let [(Heard::Asked(asked, replying), None)] = synced.heard.as_slice() else {
        panic!("one command: {:?}", synced.heard);
    };
    assert_eq!(asked.place, Place::new("!a:x"));
    assert_eq!(replying.room, "!a:x");
    let quiet = interacting("")
        .synced(&destination(), br#"{"next_batch": "s3"}"#)
        .unwrap();
    assert_eq!(
        quiet,
        Synced {
            next: "s3".to_owned(),
            heard: Vec::new()
        }
    );
    assert_eq!(
        interacting("").synced(&destination(), b"{}"),
        Err(UnreadTransaction::NotEvents)
    );
    assert_eq!(
        interacting("").synced(&destination(), b"x"),
        Err(UnreadTransaction::NotEvents)
    );
}

#[test]
fn a_sync_waits_from_where_the_last_left_off_with_herald_s_filter() {
    let first = interacting("").sync(None, 0);
    assert_eq!(first.method, Method::Get);
    let url = first.url.expose().to_string();
    assert!(
        url.starts_with("https://matrix.example/_matrix/client/v3/sync?timeout=0&filter=%7B")
            && url.contains("%22presence%22%3A%7B%22types%22%3A%5B%5D%7D")
            && url.contains("%22types%22%3A%5B%22m.room.message%22%5D"),
        "{url}"
    );
    assert!(!url.contains("since"));
    let synced = interacting("");
    assert_eq!(synced.sync_wait(), 20_000);
    let next = synced
        .sync(Some("s 2"), synced.sync_wait())
        .url
        .expose()
        .to_string();
    assert!(next.contains("timeout=20000"));
    assert!(next.contains("%22limit%22%3A20%2C"), "{next}");
    assert!(next.ends_with("&since=s%202"), "{next}");
    let header = first
        .headers
        .iter()
        .find(|(name, _)| name == "Authorization")
        .map(|(_, value)| value.expose().to_string());
    assert_eq!(header.as_deref(), Some("Bearer as-token"));
}

#[test]
fn a_sync_waits_and_reads_as_long_and_as_far_as_the_config_says() {
    let set = interacting(r#", "sync_wait": "5s", "timeline": 50"#);
    assert_eq!(set.sync_wait(), 5_000);
    let url = set
        .sync(Some("s"), set.sync_wait())
        .url
        .expose()
        .to_string();
    assert!(url.contains("timeout=5000"), "{url}");
    assert!(url.contains("%22limit%22%3A50%2C"), "{url}");
}

#[test]
fn an_answer_is_threaded_under_the_command_unless_public_once_per_part() {
    let replying = Replying {
        room: "!room:matrix.example".to_owned(),
        event: "$command".to_owned(),
        thread: None,
        named: Named::Carried,
    };
    let parts = [
        Text {
            body: "one".to_owned(),
            html: Some("<p>one</p>".to_owned()),
        },
        Text {
            body: "two".to_owned(),
            html: None,
        },
    ];
    let threaded = interacting("").answered(&replying, &parts, false);
    assert_eq!(threaded.len(), 2);
    assert_eq!(threaded[0].method, Method::Put);
    let drawn: String = digest("$command").chars().take(32).collect();
    assert_eq!(
        threaded[0].url.expose().as_str(),
        format!(
            "https://matrix.example/_matrix/client/v3/rooms/%21room%3Amatrix.example/send/m.room.message/herald.{drawn}.0"
        )
    );
    assert!(threaded[1].url.expose().ends_with(".1"));
    assert_eq!(
        serde_json::from_slice::<Value>(&threaded[0].body).unwrap(),
        json!({
            "msgtype": "m.notice",
            "body": "one",
            "format": "org.matrix.custom.html",
            "formatted_body": "<p>one</p>",
            "m.mentions": {},
            "m.relates_to": {
                "rel_type": "m.thread",
                "event_id": "$command",
                "is_falling_back": true,
                "m.in_reply_to": { "event_id": "$command" },
            },
        })
    );
    let plain = serde_json::from_slice::<Value>(&threaded[1].body).unwrap();
    assert_eq!(plain.get("format"), None);
    let public = interacting("").answered(&replying, &parts, true);
    assert_eq!(
        serde_json::from_slice::<Value>(&public[0].body).unwrap()["m.relates_to"],
        json!({ "m.in_reply_to": { "event_id": "$command" } })
    );
    let dotted = Replying {
        room: "..".to_owned(),
        ..replying
    };
    assert_eq!(interacting("").answered(&dotted, &parts, false).len(), 0);
}

#[test]
fn an_answer_to_a_command_given_in_a_thread_replies_to_it_in_that_thread_public_or_not() {
    let replying = Replying {
        room: "!room:matrix.example".to_owned(),
        event: "$command".to_owned(),
        thread: Some("$root".to_owned()),
        named: Named::Carried,
    };
    let parts = [Text {
        body: "one".to_owned(),
        html: None,
    }];
    for public in [false, true] {
        let answered = interacting("").answered(&replying, &parts, public);
        assert_eq!(
            serde_json::from_slice::<Value>(&answered[0].body).unwrap()["m.relates_to"],
            json!({
                "rel_type": "m.thread",
                "event_id": "$root",
                "is_falling_back": false,
                "m.in_reply_to": { "event_id": "$command" },
            }),
            "{public}"
        );
    }
}

#[test]
fn the_registration_owns_the_sender_alone_with_its_tokens_quoted() {
    let registration = interacting(r#", "sender": "her.ald""#).registration(
        "it's",
        "https://herald.example",
        "hs'1",
        "as2",
    );
    assert_eq!(
        registration,
        "id: 'herald-it''s'\nurl: 'https://herald.example'\nas_token: 'as2'\nhs_token: 'hs''1'\nsender_localpart: 'her.ald'\nrate_limited: true\nnamespaces:\n  users:\n    - exclusive: true\n      regex: '@her\\.ald:.*'\n  rooms: []\n  aliases: []\n"
    );
    let unlimited = interacting(r#", "rate_limited": false"#).registration(
        "matrix",
        "https://herald.example",
        "hs",
        "as",
    );
    assert!(unlimited.starts_with("id: 'herald-matrix'\n"));
    assert!(unlimited.contains("\nrate_limited: false\n"));
}

#[test]
fn the_homeserver_taking_an_answer_or_not_is_read_from_its_status() {
    let answer = |status, body: &str| Response {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    };
    assert_eq!(accepted(&answer(200, "{}")), Ok(()));
    assert_eq!(
        accepted(&answer(
            403,
            r#"{"errcode": "M_FORBIDDEN", "error": "not in room"}"#
        )),
        Err("Matrix refused it with 403: M_FORBIDDEN not in room; check what herald's credential is allowed to do there".to_owned())
    );
    assert_eq!(
        accepted(&answer(502, "")),
        Err("Matrix refused it with 502".to_owned())
    );
    assert_eq!(
        accepted(&answer(
            429,
            r#"{"errcode": "M_LIMIT_EXCEEDED", "retry_after_ms": 2000}"#
        )),
        Err("Matrix refused it with 429: M_LIMIT_EXCEEDED, and asked to wait 2s; herald sent more than the platform takes at once".to_owned())
    );
}

#[test]
fn the_destination_says_where_it_reaches_and_how_it_answers() {
    let interacting = interacting(r#", "replies": "public", "via": "sync""#);
    assert_eq!(interacting.api(), "https://matrix.example");
    assert_eq!(interacting.via(), Via::Sync);
    assert_eq!(interacting.sender(), "herald");
    assert_eq!(interacting.answering().replies, Replies::Public);
}

mod presses;
