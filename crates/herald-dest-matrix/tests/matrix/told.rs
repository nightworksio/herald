//! A press's step told in one line, a notice in the post's thread, where
//! the route's `act_line` says `thread` (ADR-0108).

use herald_core::{ActLine, Sent, Text};
use herald_dest_matrix::{Matrix, RouteOptions};
use herald_kinds::{Reach, Telling};
use herald_testing::ScriptedHttp;
use jiff::Timestamp;
use lunarlight_http::Response;
use lunarlight_secret::Secret;
use serde_json::json;

const POST: &str = "$post";

fn matrix() -> Matrix {
    Matrix::new(
        "https://matrix.example",
        Secret::named("HERALD_MATRIX_TOKEN", "test-token"),
        RouteOptions {
            room: "!abcdefg:matrix.example".to_owned(),
        },
    )
}

fn telling<'a>(text: &'a Text, post: &'a str, line: ActLine) -> Telling<'a> {
    Telling {
        post,
        text,
        line,
        name: "o/r#7",
        now: Timestamp::UNIX_EPOCH,
    }
}

#[test]
fn a_step_is_told_as_a_notice_in_the_post_s_thread_its_html_beside_its_text() {
    let http = ScriptedHttp::new(vec![Response {
        most: usize::MAX,
        status: 200,
        headers: lunarlight_http::Headers::new(),
        body: Some(json!({ "event_id": "$told" }).to_string().into_bytes()),
    }]);
    let text = Text::from_parts(
        "o/r#7 was re-run by ada".to_owned(),
        Some("<p>o/r#7 was re-run by ada</p>".to_owned()),
    );
    let sent = pollster::block_on(
        matrix()
            .tell(&http, telling(&text, POST, ActLine::Thread))
            .unwrap(),
    )
    .unwrap();
    assert!(matches!(sent, Sent::Landed(_)), "{sent:?}");
    let (url, _) = http.asked().remove(0);
    assert!(
        url.starts_with(
            "https://matrix.example/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.example/send/m.room.message/herald.told."
        ),
        "{url}"
    );
    assert_eq!(
        http.bodies(),
        [json!({
            "msgtype": "m.notice",
            "body": "o/r#7 was re-run by ada",
            "format": "org.matrix.custom.html",
            "formatted_body": "<p>o/r#7 was re-run by ada</p>",
            "m.mentions": {},
            "m.relates_to": {
                "rel_type": "m.thread",
                "event_id": POST,
                "is_falling_back": true,
                "m.in_reply_to": { "event_id": POST },
            },
        })]
    );
}

#[test]
fn a_line_matrix_has_none_of_is_not_tried_and_an_unusable_post_is_refused() {
    let http = ScriptedHttp::new(Vec::new());
    let text = Text::from_parts("line".to_owned(), None);
    for line in [ActLine::Channel, ActLine::Reply, ActLine::None] {
        assert!(matrix().tell(&http, telling(&text, POST, line)).is_none());
    }
    let sent = pollster::block_on(
        matrix()
            .tell(&http, telling(&text, "post", ActLine::Thread))
            .unwrap(),
    )
    .unwrap();
    assert!(
        matches!(&sent, Sent::Refused(why) if why.contains("Matrix event id")),
        "{sent:?}"
    );
    assert_eq!(http.asked(), Vec::<(String, Option<String>)>::new());
}

#[test]
fn a_line_longer_than_an_event_may_be_is_refused_unasked() {
    let http = ScriptedHttp::new(Vec::new());
    let text = Text::from_parts("a".repeat(60_000), None);
    let sent = pollster::block_on(
        matrix()
            .tell(&http, telling(&text, POST, ActLine::Thread))
            .unwrap(),
    )
    .unwrap();
    assert!(
        matches!(&sent, Sent::Refused(why) if why.contains("longer than a message may be")),
        "{sent:?}"
    );
    assert_eq!(http.asked(), Vec::<(String, Option<String>)>::new());
}
