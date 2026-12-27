//! The marks a Matrix post carries in its content: a post any released
//! herald made is found by them, and the marks written are the ones it
//! finds. What the room holds besides, each other member's pins included,
//! stays as it is.

use herald_core::{Announcement, Entry, Facts, ReadBack, Sent, Step};
use herald_dest_matrix::{Matrix, MatrixMarkers, RouteOptions};
use herald_ports::{Markers, MarkersError};
use herald_testing::ScriptedHttp;
use herald_testing::sample::{announcement, marker};
use lunarlight_chat::MOST_ANSWER_BYTES;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use crate::{FILLING, announced};

/// The sample route's marker and the sample announcement's, as a released
/// herald writes them into a post's content.
const MARKS: &str = r#""io.nightworks.herald.marker":"a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5","io.nightworks.herald.route":"b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6""#;

const UNREAD: &str = "the homeserver's list of the room's pinned events could not be read, so herald changes no pin in it";

fn matrix() -> Matrix {
    Matrix::new(
        "https://matrix.example/",
        Secret::named("HERALD_MATRIX_TOKEN", "test-token"),
        RouteOptions {
            room: "!abcdefg:matrix.example".to_owned(),
        },
    )
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body.as_bytes().to_vec())
}

fn whoami() -> Response {
    answer(200, r#"{"user_id":"@herald:matrix.example"}"#)
}

/// The content of the sample post, the very bytes a released herald sends
/// but for `marks`.
fn content(marks: &str) -> String {
    format!(
        r#"{{"body":"📦 php-mutation-gate v0.1.0\n\nAdded\n\n- the gate","format":"org.matrix.custom.html","formatted_body":"<h4>📦 php-mutation-gate v0.1.0</h4>\n<h2>Added</h2>\n<ul>\n<li>the gate</li>\n</ul>",{marks},"m.mentions":{{"user_ids":[]}},"msgtype":"m.text"}}"#
    )
}

/// The content of a message in the thread of `$post`, as a released herald
/// sends it.
fn reply() -> String {
    r#"{"body":"- more","format":"org.matrix.custom.html","formatted_body":"<ul>\n<li>more</li>\n</ul>","m.mentions":{},"m.relates_to":{"event_id":"$post","is_falling_back":true,"m.in_reply_to":{"event_id":"$post"},"rel_type":"m.thread"},"msgtype":"m.text"}"#.to_owned()
}

fn event(id: &str, content: &str) -> String {
    format!(
        r#"{{"content":{content},"event_id":"{id}","origin_server_ts":1,"room_id":"!abcdefg:matrix.example","sender":"@herald:matrix.example","type":"m.room.message","unsigned":{{"age":5}}}}"#
    )
}

/// A page of the room's timeline, newest first, and where the one before it
/// begins.
fn page(events: &[String], end: Option<&str>) -> Response {
    let end = end.map_or_else(String::new, |end| format!(r#","end":"{end}""#));
    let events = events.join(",");
    answer(200, &format!(r#"{{"chunk":[{events}],"start":"t0"{end}}}"#))
}

fn pinned(pins: &Value) -> Response {
    answer(200, &json!({ "pinned": pins }).to_string())
}

fn sent(id: &str) -> Facts {
    Facts {
        message: Some(id.to_owned()),
        ..Facts::default()
    }
}

fn posted() -> Entry {
    Entry::new(announcement().key).landed(Step::Post, sent("$post"))
}

/// What is read back of a room whose homeserver answers with `answers`
/// once it said who the bot is.
fn found(answers: Vec<Response>) -> Result<Option<Entry>, MarkersError> {
    let http = ScriptedHttp::new([vec![whoami()], answers].concat());
    let matrix = matrix().reading_back(ReadBack::new(3).unwrap());
    let markers = MatrixMarkers::new(&matrix, http);
    pollster::block_on(markers.entry(&announcement().key, &marker()))
}

/// What `step` is told, and each request it asks, of a homeserver that
/// answers with `answers`.
fn taken(
    step: &Step,
    entry: &Entry,
    answers: Vec<Response>,
) -> (Sent, Vec<(&'static str, String)>, Vec<Value>) {
    let http = ScriptedHttp::new(answers);
    let shown = Announcement {
        replaces: Some("$old".to_owned()),
        ..announcement()
    };
    let sent = pollster::block_on(matrix().send(&http, step, &shown, entry)).unwrap();
    (sent, http.called(), http.bodies())
}

#[test]
fn a_post_carries_the_very_marks_a_released_herald_writes_and_finds() {
    let step = Step::Chunk(1);
    let shown = Announcement {
        link: None,
        ..announcement()
    };
    let content = |step: &Step, shown: &Announcement| {
        let request = matrix().request(step, shown, &posted()).unwrap();
        String::from_utf8(request.body).unwrap()
    };
    let post = content(&Step::Post, &shown);
    for mark in MARKS.split(',') {
        assert!(post.contains(mark), "{post}");
    }
    let released: Value = serde_json::from_str(&self::content(MARKS)).unwrap();
    let mut written: Value = serde_json::from_str(&post).unwrap();
    assert_eq!(written["m.mentions"], json!({}));
    written["m.mentions"] = released["m.mentions"].clone();
    assert_eq!(written, released);
    let reply = content(&step, &announced(&step));
    assert!(!reply.contains("io.nightworks.herald"), "{reply}");
}

#[test]
fn a_page_of_read_back_reaches_a_hundred_events_back_though_a_homeserver_sends_fifteen_at_a_time() {
    let read = |others: usize| {
        let one_page = matrix().reading_back(ReadBack::new(1).unwrap());
        let others = (0..others).map(|_| page(&[], Some("t1")));
        let post = page(&[event("$post", &content(MARKS))], None);
        let answers = std::iter::once(whoami())
            .chain(others)
            .chain([post, pinned(&json!([]))])
            .collect();
        let http = ScriptedHttp::new(answers);
        let markers = MatrixMarkers::new(&one_page, &http);
        let entry = pollster::block_on(markers.entry(&announcement().key, &marker()));
        let timeline = |(_, path): &(&str, String)| path.ends_with("/messages");
        let pages = http.called().iter().filter(|call| timeline(call)).count();
        (entry.unwrap().is_some(), pages)
    };
    assert_eq!(read(6), (true, 7));
    assert_eq!(read(7), (false, 7));
}

#[test]
fn a_post_a_released_herald_made_is_found_with_its_thread_and_its_pin() {
    let timeline = [
        event("$second", &reply()),
        event("$first", &reply()),
        event("$post", &content(MARKS)),
    ];
    let held = found(vec![
        page(&timeline, Some("t9")),
        pinned(&json!(["$other", "$post"])),
    ]);
    assert_eq!(
        held.unwrap(),
        Some(
            posted()
                .landed(Step::Chunk(1), sent("$first"))
                .landed(Step::Chunk(2), sent("$second"))
                .landed(Step::Pin, Facts::default())
                .landed(Step::Unpin, Facts::default())
        )
    );
}

#[test]
fn a_post_that_carries_other_marks_or_none_is_not_found() {
    for marks in [
        MARKS.replace("a5", "a4"),
        MARKS.replace("herald", "other"),
        r#""x":"y""#.to_owned(),
    ] {
        let timeline = [event("$post", &content(&marks))];
        assert_eq!(found(vec![page(&timeline, None)]).unwrap(), None, "{marks}");
    }
}

#[test]
fn a_page_that_holds_nothing_is_read_past_while_the_room_may_hold_more() {
    let timeline = [event("$post", &content(MARKS))];
    let held = found(vec![
        page(&[], Some("t1")),
        page(&timeline, None),
        answer(404, r#"{"errcode":"M_NOT_FOUND"}"#),
    ]);
    assert_eq!(held.unwrap(), Some(posted()));
    assert_eq!(found(vec![page(&[], None)]).unwrap(), None);
}

#[test]
fn a_room_whose_page_cannot_be_read_is_not_read_as_holding_no_post() {
    for unread in ["", "{}", "not json", r#"{"chunk":[],"chunk":[]}"#] {
        assert_eq!(
            found(vec![answer(200, unread)]).unwrap_err().to_string(),
            "the destination's posts could not be read: Matrix's answer could not be read",
            "{unread:?}"
        );
    }
}

#[test]
fn a_post_is_pinned_after_every_pin_others_made_and_unpinned_from_among_them() {
    let others: Vec<String> = (0..1_500)
        .map(|pin| format!("$pinned{pin:020}"))
        .chain(["no event".to_owned()])
        .collect();
    let with = |pins: &[&str]| -> Vec<String> {
        let pins = pins.iter().map(|pin| (*pin).to_owned());
        others.iter().cloned().chain(pins).collect()
    };
    assert!(json!(others).to_string().len() > 32_768);
    let written = |step: &Step, held: &[&str]| {
        let entry = posted().landed(Step::Pin, Facts::default());
        let answers = vec![
            pinned(&json!(with(held))),
            answer(200, r#"{"event_id":"$state"}"#),
            answer(200, r#"{"event_id":"$redacted"}"#),
        ];
        let (sent, called, bodies) = taken(step, &entry, answers);
        assert!(matches!(sent, Sent::Landed(_)), "{sent:?}");
        assert_eq!(called[1].0, "PUT");
        assert!(called[1].1.ends_with("/state/m.room.pinned_events"));
        bodies[1].clone()
    };
    for (step, held, left) in [
        (Step::Pin, vec!["$old"], vec!["$old", "$post"]),
        (Step::Unpin, vec!["$old", "$post"], vec!["$post"]),
        (Step::Delete(0), vec!["$post"], vec![]),
    ] {
        assert_eq!(
            written(&step, &held),
            json!({ "pinned": with(&left) }),
            "{step:?}"
        );
    }
}

#[test]
fn a_room_whose_pins_cannot_be_read_keeps_them() {
    let entry = posted().landed(Step::Pin, Facts::default());
    let unreadable = [
        "",
        "not json",
        "[]",
        r#"{"pinned":"$other"}"#,
        r#"{"pinned":["$other",7]}"#,
        r#"{"pinned":null}"#,
        r#"{"pinned":[],"pinned":["$other"]}"#,
        &json!({ "pinned": [" ".repeat(MOST_ANSWER_BYTES)] }).to_string(),
    ];
    for unread in unreadable {
        for step in [Step::Pin, Step::Unpin, Step::Delete(0)] {
            let (sent, called, _) = taken(&step, &entry, vec![answer(200, unread)]);
            assert_eq!(
                sent,
                Sent::Refused(UNREAD.to_owned()),
                "{unread:?} {step:?}"
            );
            assert_eq!(called.len(), 1, "{unread:?} {step:?}");
        }
    }
    let timeline = [event("$post", &content(MARKS))];
    assert_eq!(
        found(vec![page(&timeline, None), answer(200, "[]")])
            .unwrap_err()
            .to_string(),
        format!("the destination's posts could not be read: {UNREAD}")
    );
}

#[test]
fn an_earlier_pin_that_is_no_event_is_passed_over_unasked() {
    let http = ScriptedHttp::new(vec![
        pinned(&json!(["no event", "", ".", "..", "$post"])),
        whoami(),
    ]);
    let unremembered = Announcement {
        replaces: None,
        ..announcement()
    };
    let sent = pollster::block_on(matrix().send(&http, &Step::Unpin, &unremembered, &posted()));
    assert_eq!(sent.unwrap(), Sent::Landed(Facts::default()));
    assert_eq!(http.called().len(), 2);
}

#[test]
fn a_room_that_pinned_nothing_yet_has_the_post_pinned_alone() {
    for (status, none) in [(200, "{}"), (404, r#"{"errcode":"M_NOT_FOUND"}"#)] {
        let answers = vec![
            answer(status, none),
            answer(200, r#"{"event_id":"$state"}"#),
        ];
        let (sent, _, bodies) = taken(&Step::Pin, &posted(), answers);
        assert_eq!(sent, Sent::Landed(Facts::default()));
        assert_eq!(bodies[1], json!({ "pinned": ["$post"] }));
    }
}

#[test]
fn a_step_no_homeserver_answers_is_not_recorded() {
    for step in [Step::Post, Step::Pin] {
        let http = ScriptedHttp::new(Vec::new());
        pollster::block_on(matrix().send(&http, &step, &announcement(), &posted())).unwrap_err();
    }
    let filled = Announcement {
        markdown: "a".repeat(FILLING),
        ..announcement()
    };
    let http = ScriptedHttp::new(vec![answer(200, r#"{"event_id":"$post"}"#)]);
    let sent = pollster::block_on(matrix().send(&http, &Step::Post, &filled, &posted())).unwrap();
    assert!(
        matches!(&sent, Sent::Landed(facts) if facts.message.as_deref() == Some("$post")),
        "{sent:?}"
    );
}
