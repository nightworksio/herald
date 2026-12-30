//! A press's step told in one line in its post's thread, by a bot posting
//! to a channel: kept in the thread, or also sent to the channel, as the
//! route's `act_line` says (ADR-0108).

use herald_core::{ActLine, Sent, Text};
use herald_dest_slack::{RouteOptions, Slack};
use herald_kinds::{Reach, Telling};
use herald_ports::Credential;
use herald_testing::ScriptedHttp;
use jiff::Timestamp;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::json;

fn slack(credential: Credential, channel: Option<&str>) -> Slack {
    Slack::new(
        credential,
        RouteOptions {
            channel: channel.map(ToOwned::to_owned),
            ..RouteOptions::default()
        },
        None,
    )
}

fn bot(channel: Option<&str>) -> Slack {
    slack(
        Credential::Bot(Secret::named("HERALD_SLACK_TOKEN", "test-token")),
        channel,
    )
}

const LINE: &str = "o/r#7 was re-run by ada";

fn telling(text: &Text, line: ActLine) -> Telling<'_> {
    Telling {
        post: "1793448000.000100",
        text,
        line,
        name: "o/r#7",
        now: Timestamp::UNIX_EPOCH,
    }
}

fn told(line: ActLine) -> serde_json::Value {
    told_by(&bot(Some("C01")), line)
}

fn told_by(slack: &Slack, line: ActLine) -> serde_json::Value {
    let http = ScriptedHttp::new(vec![Response {
        most: usize::MAX,
        status: 200,
        headers: Headers::new(),
        body: Some(
            json!({ "ok": true, "ts": "1793448000.000300" })
                .to_string()
                .into_bytes(),
        ),
    }]);
    let text = Text::from_parts(LINE.to_owned(), None);
    let sent = pollster::block_on(slack.tell(&http, telling(&text, line)).unwrap()).unwrap();
    assert!(matches!(sent, Sent::Landed(_)), "{sent:?}");
    assert_eq!(http.asked()[0].0, "https://slack.com/api/chat.postMessage");
    http.bodies().remove(0)
}

#[test]
fn a_bot_tells_a_step_in_its_post_s_thread_and_keeps_it_there() {
    assert_eq!(
        told(ActLine::Thread),
        json!({
            "channel": "C01",
            "thread_ts": "1793448000.000100",
            "text": LINE,
            "unfurl_links": false,
            "unfurl_media": false,
        })
    );
}

#[test]
fn a_bot_whose_route_says_channel_also_sends_the_line_to_the_channel() {
    assert_eq!(
        told(ActLine::Channel),
        json!({
            "channel": "C01",
            "thread_ts": "1793448000.000100",
            "text": LINE,
            "reply_broadcast": true,
            "unfurl_links": false,
            "unfurl_media": false,
        })
    );
}

#[test]
fn a_bot_of_an_org_wide_app_names_its_workspace() {
    let teamed = bot(Some("C01")).in_team(Some("T0123456789"));
    assert_eq!(
        told_by(&teamed, ActLine::Thread)["team_id"],
        json!("T0123456789")
    );
}

#[test]
fn a_line_about_a_message_slack_gave_no_timestamp_is_refused_unasked() {
    let http = ScriptedHttp::new(Vec::new());
    let text = Text::from_parts(LINE.to_owned(), None);
    let telling = Telling {
        post: "soon",
        ..telling(&text, ActLine::Thread)
    };
    assert_eq!(
        pollster::block_on(bot(Some("C01")).tell(&http, telling).unwrap()).unwrap(),
        Sent::Refused("Slack: an id is not one the vendor gives or writes".to_owned())
    );
    assert_eq!(http.asked(), []);
}

#[test]
fn a_line_slack_refuses_or_does_not_answer_is_not_told() {
    let text = Text::from_parts(LINE.to_owned(), None);
    let tell = |answers: Vec<Response>| {
        let http = ScriptedHttp::new(answers);
        let slack = bot(Some("C01"));
        pollster::block_on(slack.tell(&http, telling(&text, ActLine::Thread)).unwrap())
    };
    let refusal = br#"{"ok":false,"error":"thread_not_found"}"#.to_vec();
    assert_eq!(
        tell(vec![Response::new(200, Headers::new(), refusal)]).unwrap(),
        Sent::Refused("Slack refused it: thread_not_found".to_owned())
    );
    tell(Vec::new()).unwrap_err();
}

#[test]
fn a_webhook_a_bot_with_no_channel_or_a_line_slack_has_none_of_tells_nothing() {
    let http = ScriptedHttp::new(Vec::new());
    let text = Text::from_parts(LINE.to_owned(), None);
    let hook = slack(
        Credential::Webhook(Secret::named(
            "HERALD_SLACK_WEBHOOK",
            "https://hooks.slack.com/services/T0/B0/xyz",
        )),
        None,
    );
    assert!(hook.tell(&http, telling(&text, ActLine::Thread)).is_none());
    assert!(
        bot(None)
            .tell(&http, telling(&text, ActLine::Thread))
            .is_none()
    );
    for line in [ActLine::Reply, ActLine::None] {
        assert!(bot(Some("C01")).tell(&http, telling(&text, line)).is_none());
    }
    assert_eq!(http.asked(), []);
}
