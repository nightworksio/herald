//! A press's step told in one line by the bot: a reply in the post's
//! thread through `replyChains`, or a message of its own in the channel,
//! as the route's `act_line` says (ADR-0108).

use herald_core::{ActLine, Sent, Text};
use herald_dest_teams::Teams;
use herald_kinds::Telling;
use herald_ports::Response;
use herald_testing::ScriptedHttp;
use jiff::Timestamp;
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::bot::reached;

const CONVERSATION: &str = "https://smba.example/teams/v3/conversations/19%3Aabc%40thread.tacv2";
const LINE: &str = "o/r#7 was re-run by ada";

fn answered(status: u16, body: &Value) -> Response {
    Response {
        status,
        headers: Vec::new(),
        body: body.to_string().into_bytes(),
    }
}

fn signed_in() -> Response {
    answered(200, &json!({ "access_token": "t", "expires_in": 3600 }))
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

fn text() -> Text {
    Text {
        body: LINE.to_owned(),
        html: None,
    }
}

/// The line told as `line` on a route threading where `threads` says,
/// Teams answering `answer`: what was sent where, and what it said.
fn told(threads: Option<bool>, line: ActLine, answer: Response) -> (ScriptedHttp, Sent) {
    let reached = reached(threads);
    let http = ScriptedHttp::new(vec![signed_in(), answer]);
    let text = text();
    let sent = pollster::block_on(
        reached
            .tell(&http, telling(&text, "1700000000001", line))
            .unwrap(),
    )
    .unwrap();
    (http, sent)
}

#[test]
fn a_bot_tells_a_step_in_its_post_s_thread_or_as_a_message_of_its_own() {
    for (threads, line, path) in [
        (Some(true), ActLine::Thread, "/replyChains/1700000000001"),
        (None, ActLine::Thread, "/replyChains/1700000000001"),
        (None, ActLine::Channel, "/activities"),
    ] {
        let (http, sent) = told(threads, line, answered(201, &json!({ "id": "9" })));
        assert!(matches!(sent, Sent::Landed(_)), "{sent:?}");
        let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
        assert_eq!(asked[1], format!("{CONVERSATION}{path}"), "{line:?}");
        let card = &http.bodies()[1];
        assert_eq!(card["type"], "message");
        assert_eq!(card["attachments"][0]["content"]["body"][0]["text"], LINE);
    }
}

#[test]
fn a_line_teams_refuses_is_said_and_one_it_cannot_post_is_not_tried() {
    let (_, sent) = told(
        Some(true),
        ActLine::Thread,
        answered(
            400,
            &json!({ "error": { "code": "BadArgument", "message": "Thread not supported" } }),
        ),
    );
    assert!(
        matches!(&sent, Sent::Refused(why) if why.contains("BadArgument")),
        "{sent:?}"
    );
    let http = ScriptedHttp::new(Vec::new());
    let text = text();
    let bot = reached(Some(true));
    for line in [ActLine::Reply, ActLine::None] {
        assert!(bot.tell(&http, telling(&text, "1", line)).is_none());
    }
    let sent = pollster::block_on(
        bot.tell(&http, telling(&text, "..", ActLine::Thread))
            .unwrap(),
    )
    .unwrap();
    assert!(
        matches!(&sent, Sent::Refused(why) if why.contains("post's id")),
        "{sent:?}"
    );
    let hook = Teams::new(Secret::named(
        "HERALD_TEAMS_WEBHOOK",
        "https://contoso.webhook.office.com/hook",
    ));
    assert!(
        herald_kinds::Reach::tell(&hook, &http, telling(&text, "1", ActLine::Channel)).is_none()
    );
    assert_eq!(http.asked(), []);
}
