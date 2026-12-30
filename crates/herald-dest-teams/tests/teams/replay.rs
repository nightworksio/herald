//! A Workflows webhook against its fixture: each card's request as the
//! fixture holds it, and each answer read back into what the ledger
//! records.

use std::future::{Future, ready};

use herald_core::{Announcement, Button, Delivery, Entry, Facts, Sent, Step, WaitOptions, Waits};
use herald_dest_teams::{MESSAGE, Teams, profile};
use herald_kinds::Reached;
use herald_ports::Base;
use herald_testing::sample::in_two;
use herald_testing::{Fixture, Recorder, Replay, Scrub, sample};
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::{DynHttp, Headers, Http, HttpError, Request, Response};
use lunarlight_secret::Secret;
use serde_json::Value;

const WEBHOOK: &str = "HERALD_TEAMS_WEBHOOK";

fn url() -> String {
    [
        "https://",
        "default0.12.environment.api.example",
        "/workflows/1/invoke?sig=",
        "s1",
    ]
    .concat()
}

fn teams() -> Teams {
    Teams::new(Secret::named(WEBHOOK, url()))
}

fn send(teams: &Teams, http: &dyn DynHttp, step: &Step, announcement: &Announcement) -> Sent {
    let entry = Entry::new(announcement.key);
    pollster::block_on(teams.send(http, (step, announcement, &entry), Timestamp::UNIX_EPOCH))
        .unwrap()
}

fn refused(said: &str) -> Sent {
    Sent::Refused(said.to_owned())
}

fn replayed() -> Replay {
    Replay::of(Fixture::from_json(include_str!("../../fixtures/webhook.reference.json")).unwrap())
}

#[test]
fn a_webhook_posts_its_card_then_each_overflow_part_as_a_card_of_its_own() {
    let replay = replayed();
    let announcement = sample::announcement();
    let landed = Sent::Landed(Facts::default());
    assert_eq!(send(&teams(), &replay, &Step::Post, &announcement), landed);
    assert_eq!(
        send(
            &teams(),
            &replay,
            &Step::Chunk(1),
            &in_two(profile().limits.text)
        ),
        landed
    );
    for said in [
        refused(
            "Microsoft Teams refused it with 400: TriggerInputSchemaMismatch: The input body for trigger 'manual' of type 'Request' did not match its schema definition.",
        ),
        refused(
            "Microsoft Teams refused it with 404: workflow not found; check the names and ids the config gives",
        ),
        Sent::RetryAfter(SignedDuration::from_secs(7)),
        refused("Microsoft Teams refused it with 413"),
    ] {
        assert_eq!(send(&teams(), &replay, &Step::Post, &announcement), said);
    }
    replay.finish().unwrap();
}

#[test]
fn a_webhook_takes_no_step_but_posting_and_sends_nothing_for_one() {
    let replay = Replay::of(Fixture::default());
    let announcement = sample::announcement();
    for (step, what) in [
        (Step::Crosspost, "crosspost"),
        (Step::OpenThread, "open a thread"),
        (Step::Rename("t".to_owned()), "open a thread"),
        (Step::Pin, "pin"),
        (Step::Unpin, "pin"),
        (
            Step::Edit {
                revision: "r".to_owned(),
                part: 0,
            },
            "edit a message; a bot, given app_id and app_password, can",
        ),
        (
            Step::Delete(0),
            "delete a message; a bot, given app_id and app_password, can",
        ),
        (Step::Deliveries, "deliver to an inbox"),
        (Step::Deliver("i".to_owned()), "deliver to an inbox"),
        (Step::Updates("i".to_owned()), "deliver to an inbox"),
        (Step::Deletes, "deliver to an inbox"),
    ] {
        assert_eq!(
            send(&teams(), &replay, &step, &announcement),
            refused(&format!(
                "A Microsoft Teams Workflows webhook cannot {what}"
            )),
            "{step:?}"
        );
    }
    replay.finish().unwrap();
}

#[test]
fn it_reaches_its_url_s_own_https_origin_alone() {
    assert_eq!(
        teams().base(),
        Base::At("https://default0.12.environment.api.example")
    );
    let ported = Teams::new(Secret::named(WEBHOOK, "https://hook.example:8443/x"));
    assert_eq!(ported.base(), Base::At("https://hook.example:8443"));
    let shown = format!("{:?}", teams());
    assert!(
        shown.contains("[REDACTED:HERALD_TEAMS_WEBHOOK]") && !shown.contains("example"),
        "{shown}"
    );
}

#[test]
fn a_secret_holding_no_https_url_reaches_nothing_and_its_post_is_refused_unasked() {
    let announcement = sample::announcement();
    for held in [
        "",
        "not a url",
        "http://hook.example/x?sig=s2",
        "mailto:a@example.org",
    ] {
        let teams = Teams::new(Secret::named(WEBHOOK, held));
        assert_eq!(teams.base(), Base::Among(&[]), "{held}");
        let replay = Replay::of(Fixture::default());
        assert_eq!(
            send(&teams, &replay, &Step::Post, &announcement),
            Sent::Refused(
                "Microsoft Teams: the URL is not https, or plain http to this machine, or has a login or a fragment"
                    .to_owned()
            ),
            "{held}"
        );
        replay.finish().unwrap();
    }
}

fn leading(url: String) -> Button {
    Button {
        name: "release".to_owned(),
        label: None,
        url,
    }
}

/// Each card `announcement` is posted in, of `teams`, by the body sent and
/// the card's texts.
fn cards(teams: &Teams, announcement: &Announcement) -> Vec<(String, Vec<String>)> {
    let messages = Reached::new(teams.clone()).parts(announcement, &Delivery::default());
    (0..messages)
        .map(|index| {
            let recorder = Recorder::new(Answering);
            let step = match index {
                0 => Step::Post,
                index => Step::Chunk(index),
            };
            assert_eq!(
                send(teams, &recorder, &step, announcement),
                Sent::Landed(Facts::default())
            );
            let fixture = recorder.fixture(&Scrub::default()).unwrap();
            let body = fixture.exchanges[0].request.body.clone().unwrap();
            let texts = body["attachments"][0]["content"]["body"]
                .as_array()
                .unwrap()
                .iter()
                .map(|block| block["text"].as_str().unwrap().to_owned())
                .collect();
            (body.to_string(), texts)
        })
        .collect()
}

#[test]
fn a_card_whose_title_and_links_pass_what_a_message_holds_is_refused_before_it_is_sent() {
    let replay = Replay::of(Fixture::default());
    let mut announcement = sample::announcement();
    announcement.buttons = vec![leading(format!(
        "https://example.org/{}",
        "a".repeat(MESSAGE)
    ))];
    assert_eq!(
        send(&teams(), &replay, &Step::Post, &announcement),
        refused(
            "Microsoft Teams: a piece of the post that is never cut is longer than a message may be: it is 28474, and may be 28000"
        )
    );
    assert_eq!(
        Reached::new(teams()).parts(&announcement, &Delivery::default()),
        1
    );
    replay.finish().unwrap();
}

#[test]
fn a_link_of_any_length_a_message_holds_is_a_button() {
    let mut announcement = sample::announcement();
    let far = format!("https://example.org/{}", "a".repeat(493));
    announcement.buttons.push(leading(far.clone()));
    let cards = cards(&teams(), &announcement);
    let (body, texts) = &cards[0];
    assert!(texts.iter().all(|text| !text.contains(&far)), "{texts:?}");
    let body: Value = serde_json::from_str(body).unwrap();
    assert_eq!(
        body["attachments"][0]["content"]["actions"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        body["attachments"][0]["content"]["actions"][2]["url"],
        far.as_str()
    );
}

#[test]
fn a_card_with_no_button_shows_its_link_and_an_empty_part_writes_no_text() {
    let mut announcement = sample::announcement();
    announcement.buttons = Vec::new();
    announcement.markdown = String::new();
    let recorder = Recorder::new(Answering);
    assert_eq!(
        send(&teams(), &recorder, &Step::Post, &announcement),
        Sent::Landed(Facts::default())
    );
    let fixture = recorder.fixture(&Scrub::default()).unwrap();
    let card = &fixture.exchanges[0].request.body.as_ref().unwrap()["attachments"][0]["content"];
    assert_eq!(card.get("actions"), None);
    let link = "https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0";
    assert_eq!(
        card["body"],
        serde_json::json!([
            { "type": "TextBlock", "text": "📦 php\\-mutation\\-gate v0\\.1\\.0", "size": "Large", "weight": "Bolder", "wrap": true },
            { "type": "TextBlock", "text": format!("[{link}]({link})"), "wrap": true },
        ])
    );
}

struct Answering;

impl Http for Answering {
    fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        ready(Ok(answer(202, b"")))
    }
}

/// An `Http` answering every request with its response.
struct Answered(Response);

impl Http for Answered {
    fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        ready(Ok(self.0.clone()))
    }
}

fn answer(status: u16, body: &[u8]) -> Response {
    Response::new(status, Headers::new(), body.to_vec())
}

fn answered(teams: &Teams, response: Response) -> Sent {
    send(
        teams,
        &Answered(response),
        &Step::Post,
        &sample::announcement(),
    )
}

#[test]
fn a_refusal_says_what_teams_said_however_it_says_it_and_cut_short() {
    let long = "x".repeat(300);
    for (body, said) in [
        (
            br#"{"error":{"code":"OnlyCode"}}"#.to_vec(),
            "OnlyCode".to_owned(),
        ),
        (
            br#"{"error":{"message":"Only a message"}}"#.to_vec(),
            "Only a message".to_owned(),
        ),
        (br#"{"other":1}"#.to_vec(), r#"{"other":1}"#.to_owned()),
        (long.as_bytes().to_vec(), "x".repeat(200)),
    ] {
        assert_eq!(
            answered(&teams(), answer(400, &body)),
            refused(&format!("Microsoft Teams refused it with 400: {said}"))
        );
    }
}

#[test]
fn the_waits_the_config_sets_are_waited_where_teams_names_none() {
    let set: WaitOptions = serde_json::from_value(serde_json::json!({ "limited": "9s" })).unwrap();
    let patient = teams().waiting(Waits::of(Some(set), Waits::DEFAULT));
    assert_eq!(
        answered(&patient, answer(429, b"")),
        Sent::RetryAfter(SignedDuration::from_secs(9))
    );
    assert_eq!(
        answered(&teams(), answer(429, b"")),
        Sent::RetryAfter(SignedDuration::from_secs(5))
    );
}

#[test]
fn a_text_its_json_grows_past_what_a_message_holds_is_cut_into_cards_that_each_fit() {
    let mut announcement = sample::announcement();
    let links = 25;
    announcement.buttons = (0..links)
        .map(|n| leading(format!("https://example.org/{n}/{}", "a".repeat(480))))
        .collect();
    announcement.markdown = format!("{} ", "\"".repeat(9)).repeat(450);
    let cards = cards(&teams(), &announcement);
    assert!(cards.len() > 1);
    for (body, _) in &cards {
        assert!(body.len() <= MESSAGE, "{}", body.len());
    }
    let first = cards[0].0.len();
    assert!(first > MESSAGE - 100, "{first}");
    let quoted: usize = cards
        .iter()
        .enumerate()
        .map(|(index, (_, texts))| texts[usize::from(index == 0)].matches('"').count())
        .sum();
    assert_eq!(quoted, 9 * 450);
}
