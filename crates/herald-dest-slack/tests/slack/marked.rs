//! The marks a Slack post carries in its metadata: a post any released
//! herald made is found by them, and the marks written are the ones it
//! finds, so a post whose answer was lost is found and not made again.

use herald_core::{Announcement, Entry, Facts, Sent, Step};
use herald_dest_slack::{Credential, RouteOptions, Slack, SlackMarkers};
use herald_ports::{Markers, MarkersError};
use herald_testing::ScriptedHttp;
use herald_testing::sample::{announcement, in_two, marker};
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use crate::announced;

const CHANNEL: &str = "C0123456789";
const POST: &str = "1793448000.000100";
const OLD: &str = "1793000000.000100";

/// The sample announcement's metadata, as a released herald writes it.
const METADATA: &str = r#"{"event_payload":{"marker":"a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5","route":"b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6"},"event_type":"herald_announcement"}"#;

fn slack() -> Slack {
    Slack::new(
        Credential::Bot(Secret::named("HERALD_SLACK_TOKEN", "xoxb-test")),
        RouteOptions {
            channel: Some(CHANNEL.to_owned()),
            subscribe: None,
        },
        None,
    )
}

/// The sample post, the very message a released herald sends.
fn released() -> Value {
    let link = "<https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0>";
    let title = "📦 php-mutation-gate v0.1.0";
    let text = "*Added*\n\n• the gate";
    let section =
        |text: &str| json!({ "type": "section", "text": { "type": "mrkdwn", "text": text } });
    json!({
        "channel": CHANNEL,
        "text": format!("{title}\n\n{text}\n\n{link}"),
        "blocks": [
            { "type": "header", "text": { "type": "plain_text", "text": title, "emoji": true } },
            section(text),
            section(link),
        ],
        "unfurl_links": false,
        "unfurl_media": false,
        "metadata": serde_json::from_str::<Value>(METADATA).unwrap(),
    })
}

/// `message`, what a bot sent, as Slack gives it back.
fn given_back(message: &Value, ts: &str) -> Value {
    let mut back = json!({
        "type": "message", "bot_id": "B01", "app_id": "A01", "user": "U0HERALD01", "ts": ts,
    });
    for member in ["text", "blocks", "metadata", "thread_ts"] {
        if let Some(value) = message.get(member) {
            back[member] = value.clone();
        }
    }
    back
}

fn answer(body: &Value) -> Response {
    Response::new(200, Headers::new(), body.to_string().into_bytes())
}

/// Who the bot is, and which app it belongs to.
fn who() -> Vec<Response> {
    vec![
        answer(&json!({ "ok": true, "bot_id": "B01" })),
        answer(&json!({ "ok": true, "bot": { "id": "B01", "app_id": "A01" } })),
    ]
}

fn listed(messages: &[Value]) -> Response {
    answer(&json!({ "ok": true, "messages": messages }))
}

fn sent(ts: &str) -> Facts {
    Facts {
        message: Some(ts.to_owned()),
        ..Facts::default()
    }
}

fn posted() -> Entry {
    Entry::new(announcement().key).landed(Step::Post, sent(POST))
}

fn body(step: &Step, shown: &Announcement) -> Value {
    let request = slack().request(step, shown, &posted()).unwrap();
    serde_json::from_slice(&request.body).unwrap()
}

/// What is read back of a channel whose Slack answers with `answers` once it
/// said who the bot is.
fn found(answers: Vec<Response>) -> Result<Option<Entry>, MarkersError> {
    let http = ScriptedHttp::new([who(), answers].concat());
    let slack = slack();
    let markers = SlackMarkers::new(&slack, http);
    pollster::block_on(markers.entry(&announcement().key, &marker()))
}

#[test]
fn a_post_is_the_very_message_a_released_herald_sends_and_finds_but_for_its_verbatim_sections() {
    let mut written = body(&Step::Post, &announcement());
    assert_eq!(
        written["metadata"],
        serde_json::from_str::<Value>(METADATA).unwrap()
    );
    for block in written["blocks"].as_array_mut().unwrap() {
        if block["type"] == "section" {
            let text = block["text"].as_object_mut().unwrap();
            assert_eq!(text.remove("verbatim"), Some(json!(true)));
        }
    }
    assert_eq!(written, released());
    let step = Step::Chunk(1);
    assert_eq!(body(&step, &announced(&step)).get("metadata"), None);
}

#[test]
fn a_post_a_released_herald_made_is_found_with_its_thread_and_its_pin() {
    let mut post = given_back(&released(), POST);
    post["pinned_to"] = json!([CHANNEL]);
    let reply = json!({ "text": "• more", "thread_ts": POST });
    let first = given_back(&reply, "1793448000.000200");
    let second = given_back(&reply, "1793448000.000300");
    let held = found(vec![
        listed(std::slice::from_ref(&post)),
        listed(&[post, first, second]),
    ]);
    assert_eq!(
        held.unwrap(),
        Some(
            posted()
                .landed(Step::Chunk(1), sent("1793448000.000200"))
                .landed(Step::Chunk(2), sent("1793448000.000300"))
                .landed(Step::Pin, Facts::default())
                .landed(Step::Unpin, Facts::default())
        )
    );
}

#[test]
fn a_post_this_herald_makes_is_found_as_slack_gives_it_back() {
    let post = given_back(&body(&Step::Post, &announcement()), POST);
    let held = found(vec![listed(std::slice::from_ref(&post)), listed(&[post])]);
    assert_eq!(held.unwrap(), Some(posted()));
}

#[test]
fn a_post_that_carries_other_marks_or_another_app_s_is_not_found() {
    let marks = |metadata: &str| {
        let mut post = given_back(&released(), POST);
        post["metadata"] = serde_json::from_str(metadata).unwrap();
        post
    };
    let mut other_app = given_back(&released(), POST);
    other_app["app_id"] = json!("A02");
    let mut no_app = given_back(&released(), POST);
    no_app.as_object_mut().unwrap().remove("app_id");
    let mut other_bot = given_back(&released(), POST);
    other_bot["bot_id"] = json!("B02");
    for post in [
        marks(&METADATA.replace("a5", "a4")),
        marks(&METADATA.replace("herald_announcement", "other")),
        marks("{}"),
        other_app,
        no_app,
        other_bot,
    ] {
        assert_eq!(
            found(vec![listed(std::slice::from_ref(&post))]).unwrap(),
            None,
            "{post}"
        );
    }
}

#[test]
fn a_channel_whose_page_cannot_be_read_is_not_read_as_holding_no_post() {
    let nested = format!(
        r#"{{"ok":true,"messages":[{}{}]}}"#,
        "[".repeat(64),
        "]".repeat(64)
    );
    for unread in [
        nested.as_str(),
        "",
        "not json",
        "{}",
        r#"{"ok":true}"#,
        r#"{"ok":false}"#,
        r#"{"ok":true,"messages":[],"messages":[]}"#,
    ] {
        let page = Response::new(200, Headers::new(), unread.as_bytes().to_vec());
        assert_eq!(
            found(vec![page]).unwrap_err().to_string(),
            "the destination's posts could not be read: Slack's answer could not be read",
            "{unread:?}"
        );
    }
}

#[test]
fn a_bot_whose_app_slack_does_not_say_reads_no_post_back() {
    let bot = answer(&json!({ "ok": true, "bot_id": "B01" }));
    for named in [
        json!({ "ok": true }),
        json!({ "ok": true, "bot": { "id": "B02", "app_id": "A01" } }),
        json!({ "ok": true, "bot": { "id": "B01" } }),
    ] {
        let http = ScriptedHttp::new(vec![bot.clone(), answer(&named)]);
        let slack = slack();
        let markers = SlackMarkers::new(&slack, http);
        assert_eq!(
            pollster::block_on(markers.entry(&announcement().key, &marker()))
                .unwrap_err()
                .to_string(),
            "the destination's posts could not be read: Slack did not say which app the bot belongs to",
            "{named}"
        );
    }
}

#[test]
fn whom_the_token_names_and_its_app_are_asked_for_once() {
    let page = || listed(&[]);
    let http = ScriptedHttp::new([who(), vec![page(), page()]].concat());
    let slack = slack();
    let markers = SlackMarkers::new(&slack, &http);
    for _ in 0..2 {
        let read = pollster::block_on(markers.entry(&announcement().key, &marker()));
        assert_eq!(read.unwrap(), None);
    }
    assert_eq!(http.requests().len(), 4);
}

/// The most bytes of the answer to a step read back from the channel.
const PAGE: usize = 4 * 1024 * 1024;

#[test]
fn a_page_of_the_channel_or_of_its_pins_is_read_up_to_four_mebibytes() {
    let http = ScriptedHttp::new([who(), vec![listed(&[])]].concat());
    let slack = slack();
    let markers = SlackMarkers::new(&slack, &http);
    assert_eq!(
        pollster::block_on(markers.entry(&announcement().key, &marker())).unwrap(),
        None
    );
    assert_eq!(http.requests()[2].most, Some(PAGE));
    let pins = slack
        .request(&Step::Unpin, &announcement(), &posted())
        .unwrap();
    assert_eq!(pins.most, Some(PAGE));
}

#[test]
fn an_earlier_pin_a_released_herald_made_is_unpinned_and_the_new_post_s_kept() {
    let earlier = given_back(&released(), OLD);
    let pin = |message: &Value| {
        let mut message = message.clone();
        message.as_object_mut().unwrap().remove("metadata");
        json!({ "type": "message", "channel": CHANNEL, "message": message })
    };
    let pins = [pin(&given_back(&released(), POST)), pin(&earlier)];
    let answers = vec![
        answer(&json!({ "ok": true, "items": pins })),
        listed(&[earlier]),
        answer(&json!({ "ok": true })),
    ];
    let http = ScriptedHttp::new([who(), answers].concat());
    let sent = pollster::block_on(slack().send(&http, &Step::Unpin, &announcement(), &posted()));
    assert_eq!(sent.unwrap(), Sent::Landed(Facts::default()));
    assert_eq!(http.called().last().unwrap().1, "/api/pins.remove");
    assert_eq!(
        http.bodies().last(),
        Some(&json!({ "channel": CHANNEL, "timestamp": OLD }))
    );
}

#[test]
fn an_edit_shows_the_message_its_step_posts_keeps_its_marks_and_leaves_its_unfurling() {
    for part in [0, 1] {
        let edit = Step::Edit {
            revision: "r2".to_owned(),
            part,
        };
        let shown = if part == 0 {
            announcement()
        } else {
            in_two(3_000)
        };
        let entry = posted().landed(Step::Chunk(1), sent("1793448000.000200"));
        let step = if part == 0 {
            Step::Post
        } else {
            Step::Chunk(1)
        };
        let mut posted = body(&step, &shown);
        let members = posted.as_object_mut().unwrap();
        for member in ["unfurl_links", "unfurl_media"] {
            assert_eq!(members.remove(member), Some(json!(false)));
        }
        members.remove("thread_ts");
        let ts = if part == 0 { POST } else { "1793448000.000200" };
        members.insert("ts".to_owned(), json!(ts));
        let edited = slack().request(&edit, &shown, &entry).unwrap();
        let edited: Value = serde_json::from_slice(&edited.body).unwrap();
        assert_eq!(edited, posted);
        assert_eq!(edited.get("metadata").is_some(), part == 0);
    }
}
