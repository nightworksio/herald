//! A press's step told in one line by the bot: in the post's thread, the
//! thread started from the post where Discord knows none, or as a reply to
//! the post in its channel, as the route's `act_line` says (ADR-0108).

use herald_core::{ActLine, Sent, Text};
use herald_dest_discord::{Credential, Discord, RouteOptions};
use herald_kinds::{Reach, Telling};
use herald_testing::ScriptedHttp;
use jiff::Timestamp;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

const API: &str = "https://discord.com/api/v10";
const CHANNEL: &str = "1566184281406177531";
const POST: &str = "1566184281406177999";
const LINE: &str = "o/r#7 was re-run by ada";

fn discord(credential: Credential, channel: Option<&str>) -> Discord {
    Discord::new(
        credential,
        RouteOptions {
            channel: channel.map(ToOwned::to_owned),
            forum: false,
            subscribe: None,
            viewers: Vec::new(),
        },
        None,
    )
}

fn token() -> Credential {
    Credential::Bot(Secret::named("HERALD_DISCORD_TOKEN", "test-token"))
}

fn bot() -> Discord {
    discord(token(), Some(CHANNEL))
}

fn answered(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string().into_bytes())
}

fn landed() -> Response {
    answered(200, &json!({ "id": "1566184281406178000" }))
}

fn unknown() -> Response {
    answered(404, &json!({ "code": 10003, "message": "Unknown Channel" }))
}

fn refused() -> Response {
    answered(
        400,
        &json!({ "code": 50035, "message": "Invalid Form Body" }),
    )
}

fn text() -> Text {
    Text::from_parts(LINE.to_owned(), None)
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

/// The line told by `discord` as `line`, Discord answering `answers`:
/// what was sent where, and what it said.
fn told(
    discord: &Discord,
    line: ActLine,
    answers: Vec<Response>,
) -> (Vec<String>, Vec<Value>, Sent) {
    let http = ScriptedHttp::new(answers);
    let text = text();
    let sent =
        pollster::block_on(discord.tell(&http, telling(&text, POST, line)).unwrap()).unwrap();
    let asked = http.asked().into_iter().map(|(url, _)| url).collect();
    (asked, http.bodies(), sent)
}

fn message() -> Value {
    json!({ "content": LINE, "allowed_mentions": { "parse": [] } })
}

#[test]
fn a_bot_tells_a_step_in_the_post_s_thread_where_it_has_one() {
    let (asked, bodies, sent) = told(&bot(), ActLine::Thread, vec![landed()]);
    assert!(matches!(sent, Sent::Landed(_)), "{sent:?}");
    assert_eq!(asked, [format!("{API}/channels/{POST}/messages")]);
    assert_eq!(bodies, [message()]);
}

#[test]
fn a_bot_starts_the_post_s_thread_named_as_its_pull_request_where_discord_knows_none() {
    let (asked, bodies, sent) = told(&bot(), ActLine::Thread, vec![unknown(), landed(), landed()]);
    assert!(matches!(sent, Sent::Landed(_)), "{sent:?}");
    assert_eq!(
        asked,
        [
            format!("{API}/channels/{POST}/messages"),
            format!("{API}/channels/{CHANNEL}/messages/{POST}/threads"),
            format!("{API}/channels/{POST}/messages"),
        ]
    );
    assert_eq!(
        bodies,
        [
            message(),
            json!({ "name": "o/r#7", "auto_archive_duration": 10080 }),
            message(),
        ]
    );
}

#[test]
fn a_thread_started_for_a_line_is_named_as_discord_takes_a_name() {
    let http = ScriptedHttp::new(vec![unknown(), landed(), landed()]);
    let text = text();
    let name = format!("o/r\n{}", "n".repeat(100));
    let telling = Telling {
        name: &name,
        ..telling(&text, POST, ActLine::Thread)
    };
    pollster::block_on(bot().tell(&http, telling).unwrap()).unwrap();
    assert_eq!(
        http.bodies()[1]["name"],
        json!(format!("o/r{}\u{2026}", "n".repeat(96)))
    );
}

#[test]
fn a_thread_discord_would_not_start_is_said_where_the_line_still_did_not_land() {
    let said = |answers: Vec<Response>| told(&bot(), ActLine::Thread, answers).2;
    let unstarted = said(vec![unknown(), refused(), unknown()]);
    assert!(
        matches!(&unstarted, Sent::Refused(why) if why.contains("50035")),
        "{unstarted:?}"
    );
    let untold = said(vec![unknown(), landed(), refused()]);
    assert!(
        matches!(&untold, Sent::Refused(why) if why.contains("50035")),
        "{untold:?}"
    );
    let raced = said(vec![unknown(), refused(), landed()]);
    assert!(matches!(raced, Sent::Landed(_)), "{raced:?}");
    let failed = said(vec![refused()]);
    assert!(
        matches!(&failed, Sent::Refused(why) if why.contains("50035")),
        "{failed:?}"
    );
}

#[test]
fn a_bot_whose_route_says_reply_replies_to_the_post_in_its_channel_and_starts_no_thread() {
    let (asked, bodies, sent) = told(&bot(), ActLine::Reply, vec![unknown()]);
    assert!(matches!(sent, Sent::Refused(_)), "{sent:?}");
    assert_eq!(asked, [format!("{API}/channels/{CHANNEL}/messages")]);
    let mut reply = message();
    reply["message_reference"] = json!({ "message_id": POST, "fail_if_not_exists": false });
    assert_eq!(bodies, [reply]);
}

#[test]
fn a_webhook_a_line_discord_has_none_of_or_an_unusable_post_tells_nothing() {
    let http = ScriptedHttp::new(Vec::new());
    let text = text();
    let hook = discord(
        Credential::Webhook(Secret::named(
            "HERALD_DISCORD_WEBHOOK",
            "https://discord.com/api/webhooks/1/x",
        )),
        None,
    );
    assert!(
        hook.tell(&http, telling(&text, POST, ActLine::Thread))
            .is_none()
    );
    for line in [ActLine::Channel, ActLine::None] {
        assert!(bot().tell(&http, telling(&text, POST, line)).is_none());
    }
    for (discord, post) in [(bot(), "not-a-snowflake"), (discord(token(), None), POST)] {
        let sent = pollster::block_on(
            discord
                .tell(&http, telling(&text, post, ActLine::Thread))
                .unwrap(),
        )
        .unwrap();
        assert!(matches!(sent, Sent::Refused(_)), "{sent:?}");
    }
    assert_eq!(http.asked(), Vec::<(String, Option<String>)>::new());
}
