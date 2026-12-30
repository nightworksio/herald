//! How many messages an announcement is posted in, what each holds, and what
//! Slack's answer to a step means.

use herald_core::{
    Acts, Announcement, Delivery, Entry, Facts, MentionStyle, OfferId, Offered, PlannedJob, Room,
    Sent, Step, Subscribe, Symbols, Target, Title, Verb, chunk,
};
use herald_dest_slack::{
    Credential, DestinationOptions, MARKUP, RouteOptions, Slack, SlackKind, profile,
};
use herald_kinds::{DestinationKind, Fault, Reached};
use herald_testing::ScriptedHttp;
use herald_testing::sample::{self, announcement};
use jiff::SignedDuration;
use lunarlight_http::{Headers, Request, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use crate::subscribing;

const CHANNEL: &str = "C0123456789";
const POST: &str = "1793448000.000100";
const REPLY: &str = "1793448000.000200";

fn routed(route: RouteOptions) -> Slack {
    let token = Secret::named("HERALD_SLACK_TOKEN", "xoxb-test");
    Slack::new(Credential::Bot(token), route, None)
}

fn bot() -> Slack {
    routed(RouteOptions {
        channel: Some(CHANNEL.to_owned()),
        subscribe: None,
    })
}

fn webhook() -> Slack {
    let url = "https://hooks.slack.com/services/T0/B0/xyz";
    Slack::new(
        Credential::Webhook(Secret::named("HERALD_SLACK_WEBHOOK", url)),
        RouteOptions::default(),
        None,
    )
}

fn in_two() -> Announcement {
    sample::in_two(profile(true).limits.text)
}

fn sent(ts: &str) -> Facts {
    Facts {
        message: Some(ts.to_owned()),
        ..Facts::default()
    }
}

/// The sample's record once two messages of it landed.
fn landed() -> Entry {
    Entry::new(announcement().key)
        .landed(Step::Post, sent(POST))
        .landed(Step::Chunk(1), sent(REPLY))
}

fn step(index: u32) -> Step {
    match index {
        0 => Step::Post,
        index => Step::Chunk(index),
    }
}

fn edit(part: u32) -> Step {
    Step::Edit {
        revision: "r2".to_owned(),
        part,
    }
}

fn parts(slack: &Slack, shown: &Announcement) -> u32 {
    Reached::new(slack.clone()).parts(shown, &Delivery::default())
}

fn asked(slack: &Slack, step: &Step, shown: &Announcement) -> Request {
    slack.request(step, shown, &landed()).unwrap()
}

fn content(slack: &Slack, step: &Step, shown: &Announcement) -> Value {
    serde_json::from_slice(&asked(slack, step, shown).body).unwrap()
}

fn first(shown: &Announcement) -> Value {
    content(&bot(), &Step::Post, shown)
}

/// The text of each section of `content`.
fn sections(content: &Value) -> Vec<&str> {
    content["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|block| block["type"] == "section")
        .map(|block| block["text"]["text"].as_str().unwrap())
        .collect()
}

/// The sample announcement, its body `markdown`, leading nowhere.
fn saying(markdown: &str) -> Announcement {
    Announcement {
        markdown: markdown.to_owned(),
        link: None,
        ..announcement()
    }
}

fn told(slack: &Slack, step: &Step, status: u16, body: &str) -> Sent {
    let answer = Response::new(status, Headers::new(), body.as_bytes().to_vec());
    let permalink = Response::new(200, Headers::new(), br#"{"ok":false}"#.to_vec());
    let http = ScriptedHttp::new(vec![answer, permalink]);
    pollster::block_on(slack.send(&http, step, &announcement(), &landed())).unwrap()
}

/// Bodies of the shapes a release's notes take, most of them longer than a
/// message, and some as long as each message may be.
fn bodies() -> Vec<String> {
    let link = format!("https://example.org/{}", "a".repeat(1_700));
    let table = "| `a_b` | reads *all* of [it](https://example.org/a_b) |\n".repeat(110);
    let code = "let a = b * c;\n".repeat(600);
    let mut bodies = vec![
        String::new(),
        "## Added\n\n- the gate\n".to_owned(),
        "a title\n===\n\n# One\n#### Four\n\ntext\n\n---\n\nmore\r\n".to_owned(),
        "word ".repeat(1_700),
        "- [x] an *item*, `code` and a [link](https://example.org/a_b)\n- [ ] ~~no~~\n".repeat(60),
        "1. an item\n   - nested *deep*\n     - and deeper\n".repeat(120),
        "> quoted **words** by @octocat\n>\n".repeat(200),
        "\u{e9}\u{1f600}\u{1f469}\u{200d}\u{1f467} \u{65e5}\u{672c}\u{8a9e}\u{3002} ".repeat(290),
        format!("[a link]({link}) and <{link}>\n\n").repeat(3),
        "@octocat fixed #12 in https://github.com/o/r/pull/12 (_thanks_)\n".repeat(90),
        "a\\*b \\_c\\_ &amp; 5 * 3 * 2 <@U123> <!here> @everyone \"q\"\n".repeat(110),
        format!("| Name | What it does |\n| --- | --- |\n{table}"),
        format!("before\n\n```rust\n{code}```\n\nafter\n"),
        "mail me@example.org or see www.example.org\n".repeat(150),
    ];
    bodies.extend([3_000, 3_001].map(|letters| "a".repeat(letters)));
    bodies.extend(["\\\"", "\u{1}\u{7f}", "<&>"].map(|escaped| escaped.repeat(3_000)));
    bodies
}

#[test]
fn every_message_holds_the_part_herald_s_own_cut_gives_it() {
    let limits = profile(true).limits;
    let room = Room {
        measure: profile(true).measure,
        first: limits.text,
        rest: limits.followup,
    };
    let title = "📦 php-mutation-gate v0.1.0";
    for markdown in bodies() {
        let shown = saying(&markdown);
        let own = chunk(&markdown, MARKUP, room);
        let about: String = markdown.chars().take(60).collect();
        let slack = bot();
        let parts = parts(&slack, &shown);
        assert_eq!(parts, u32::try_from(own.len()).unwrap().max(1), "{about:?}");
        for (index, part) in (0..parts).zip(&own) {
            let content = content(&slack, &step(index), &shown);
            let held: Vec<&str> = [part.body()]
                .into_iter()
                .filter(|text| !text.is_empty())
                .collect();
            assert_eq!(sections(&content), held, "{about:?} {index}");
            let text = match (index, part.body()) {
                (0, "") => title.to_owned(),
                (0, text) => format!("{title}\n\n{text}"),
                (_, text) => text.to_owned(),
            };
            assert_eq!(content["text"], json!(text), "{about:?} {index}");
        }
    }
}

/// The longest body herald cuts as Markdown, in bytes.
const LONGEST: usize = 262_144;

/// Cuts `body` on a thread of its own, within ten seconds.
#[allow(
    clippy::disallowed_methods,
    reason = "a cut slower than near linear fails at the deadline instead of running on"
)]
fn cut_in_time(body: String) {
    let (done, cut) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (slack, shown) = (bot(), saying(&body));
        let parts = parts(&slack, &shown);
        let last = content(&slack, &step(parts - 1), &shown);
        done.send((parts, last))
    });
    let (parts, last) = cut
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    assert!(parts > 80, "{parts}");
    let last = sections(&last);
    assert_eq!(last.len(), 1);
    assert!(last[0].chars().count() <= 3_000);
}

#[test]
fn a_long_body_on_one_line_with_addresses_in_it_is_cut_in_time_near_linear_in_its_length() {
    let run = format!(
        "{}https://example.org/a_b?c=1 me@example.org ",
        "word ".repeat(800)
    );
    cut_in_time(run.repeat(LONGEST / run.len()));
}

#[test]
fn a_long_line_of_addresses_alone_is_cut_in_time_near_linear_in_its_length() {
    for words in [
        "see https://example.org/a_b?c=1&d=2 ",
        "www.example.org me@example.org ",
    ] {
        cut_in_time(words.repeat(LONGEST / words.len()));
    }
}

#[test]
fn a_section_is_sent_verbatim_holding_each_address_its_markdown_writes_as_a_link() {
    let deep = format!("{}https://example.org/deep", "> ".repeat(200));
    let literal = format!("{}https://example.org/deep", "&gt; ".repeat(200));
    for (markdown, shown) in [
        (
            "see https://example.org/a or me@example.org",
            "see <https://example.org/a> or <mailto:me@example.org|me@example.org>",
        ),
        ("see example.org/a", "see example.org/a"),
        ("ftp://example.org/a", "ftp://example.org/a"),
        (
            "<a href=\"https://example.org/a\">",
            "&lt;a href=\"https://example.org/a\"&gt;",
        ),
        (deep.as_str(), literal.as_str()),
        ("#general and @here", "#general and @here"),
    ] {
        let content = first(&saying(markdown));
        assert_eq!(sections(&content), [shown], "{markdown}");
        assert_eq!(content["blocks"][1]["text"]["verbatim"], json!(true));
    }
}

#[test]
fn a_post_shows_its_link_as_the_address_it_leads_to() {
    for (link, shown) in [
        ("https://example.org/a#b", "<https://example.org/a#b>"),
        ("HTTPS://example.org/a b", "<https://example.org/a%20b>"),
        (
            "https://example.org/?a=1&lt;=2|x",
            "<https://example.org/?a=1&amp;lt;=2%7Cx>",
        ),
    ] {
        let content = first(&Announcement {
            link: Some(link.to_owned()),
            markdown: String::new(),
            ..announcement()
        });
        assert_eq!(sections(&content), [shown], "{link}");
    }
}

#[test]
fn a_title_is_shown_on_one_line_and_a_blank_one_is_the_project() {
    for (title, shown) in [
        ("a <b> & c", "a <b> & c"),
        (" a\tb  c ", "a b c"),
        (" ", "php-mutation-gate"),
    ] {
        let titled = Announcement {
            title: Title::new(title),
            ..saying("")
        };
        assert_eq!(first(&titled)["blocks"][0]["text"]["text"], json!(shown));
    }
}

#[test]
fn a_post_slack_has_no_section_for_is_not_sent_and_counts_one_message() {
    let http = ScriptedHttp::new(Vec::new());
    let long = Announcement {
        link: Some(format!("https://example.org/{}", "a".repeat(3_000))),
        ..announcement()
    };
    let refused = pollster::block_on(bot().send(&http, &Step::Post, &long, &landed())).unwrap();
    assert_eq!(
        refused,
        Sent::Refused(
            "Slack: a piece of the post that is never cut is longer than a message may be: it is 3022, and may be 3000"
                .to_owned()
        )
    );
    assert_eq!(parts(&bot(), &long), 1);
    assert_eq!(parts(&bot(), &in_two()), 2);
    assert_eq!(parts(&routed(RouteOptions::default()), &in_two()), 1);
    assert_eq!(http.asked(), []);
}

fn members(lengths: &[usize]) -> Vec<String> {
    lengths
        .iter()
        .enumerate()
        .map(|(user, length)| format!("U{user:0digits$}", digits = length - 1))
        .collect()
}

/// Whom each message of the sample mentions, spread as herald's own room
/// spreads `users`.
fn mentioned(users: &[String]) -> Vec<Vec<String>> {
    let MentionStyle::Users(room) = profile(true).features.mentions else {
        panic!("Slack mentions users");
    };
    let mut spread = room.spread(users.to_vec()).into_iter();
    let shown = Announcement {
        mentioned: spread.next().unwrap(),
        mentioned_after: spread.collect(),
        ..saying("")
    };
    let slack = bot();
    (0..parts(&slack, &shown))
        .map(|index| {
            let content = content(&slack, &step(index), &shown);
            sections(&content)
                .iter()
                .flat_map(|section| section.split(' '))
                .map(|mention| mention.replace(['<', '>', '@'], ""))
                .collect()
        })
        .collect()
}

#[test]
fn members_past_what_a_section_holds_are_mentioned_in_messages_after_the_text() {
    let everyone = members(&[11; 450]);
    let spread = mentioned(&everyone);
    assert_eq!(
        spread.iter().map(Vec::len).collect::<Vec<_>>(),
        [200, 200, 50]
    );
    assert_eq!(spread.concat(), everyone);
}

#[test]
fn a_section_of_mentions_is_filled_to_its_last_character() {
    let filling: Vec<usize> = std::iter::repeat_n(11, 199).chain([12, 11]).collect();
    let spread = mentioned(&members(&filling));
    assert_eq!(spread.iter().map(Vec::len).collect::<Vec<_>>(), [200, 1]);
}

#[test]
fn a_member_named_twice_is_mentioned_once() {
    let named = ["U0123ABCD", "U0123ABCE", "U0123ABCD"].map(ToOwned::to_owned);
    assert_eq!(mentioned(&named), [["U0123ABCD", "U0123ABCE"]]);
}

fn offered(verb: Verb, byte: u8) -> Offered {
    Offered {
        verb,
        id: OfferId::drawn([byte; herald_core::OFFER_BYTES]),
        snoozes: None,
    }
}

fn acts() -> Acts {
    Acts {
        target: Target {
            host: "github.com".to_owned(),
            repository: "acme/wid_get".to_owned(),
            number: 7,
            head: Some("0123456789abcdef".to_owned()),
            page: "https://github.com/acme/wid_get/pull/7/files".to_owned(),
            source: None,
            rule: None,
            job: Some(PlannedJob {
                run: "11".to_owned(),
                job: "12".to_owned(),
            }),
        },
        offered: vec![offered(Verb::Rerun, 4), offered(Verb::Review, 3)],
        lasts: herald_core::OFFER_LASTS,
        confirm: herald_core::Confirm::SignIn,
    }
}

/// The buttons of [`acts`]: each names its offer, and each but Review opens
/// Slack's confirm dialog.
fn acting() -> [Value; 2] {
    let plain = |text: &str| json!({ "type": "plain_text", "text": text });
    [
        json!({
            "type": "button",
            "action_id": offered(Verb::Rerun, 4).button(),
            "text": plain("Re-run"),
            "confirm": {
                "title": plain("Act on the forge?"),
                "text": plain(
                    "acme/wid_get#7 at 0123456: herald will re-run its failed job 12 once."
                ),
                "confirm": plain("Confirm"),
                "deny": plain("Cancel"),
            },
        }),
        json!({
            "type": "button",
            "action_id": offered(Verb::Review, 3).button(),
            "text": plain("Review"),
        }),
    ]
}

/// The buttons `slack` shows in the message `step` of `shown`: those of its
/// last block, where that holds buttons.
fn buttons(slack: &Slack, step: &Step, shown: &Announcement) -> Vec<Value> {
    let content = content(slack, step, shown);
    assert!(content["text"].is_string() && content["channel"] == json!(CHANNEL));
    let blocks = content["blocks"].as_array().unwrap();
    let held = |block: &Value| block["type"] == "actions";
    assert!(!blocks.iter().rev().skip(1).any(held), "{blocks:?}");
    let last = blocks.last().filter(|block| held(block));
    last.map(|block| block["elements"].as_array().unwrap().clone())
        .unwrap_or_default()
}

#[test]
fn a_first_message_and_its_edit_end_with_one_row_of_the_buttons_it_offers() {
    let route = |button| {
        routed(RouteOptions {
            channel: Some(CHANNEL.to_owned()),
            subscribe: Some(Subscribe { button }),
        })
    };
    let shown = Announcement {
        acts: Some(acts()),
        ..in_two()
    };
    let subscribe = subscribing("Subscribe");
    for step in [Step::Post, edit(0)] {
        let both = [vec![subscribe.clone()], acting().to_vec()].concat();
        assert_eq!(buttons(&route(true), &step, &shown), both);
        assert_eq!(buttons(&route(false), &step, &shown), acting());
        assert_eq!(
            buttons(&route(true), &step, &in_two()),
            std::slice::from_ref(&subscribe)
        );
        assert_eq!(buttons(&bot(), &step, &in_two()), Vec::<Value>::new());
    }
    for step in [Step::Chunk(1), edit(1)] {
        assert_eq!(buttons(&route(true), &step, &shown), Vec::<Value>::new());
    }
}

#[test]
fn a_press_whose_confirm_text_slack_has_no_room_for_is_refused_unasked() {
    let http = ScriptedHttp::new(Vec::new());
    let mut offering = acts();
    offering.target.repository = format!("acme/{}", "a".repeat(300));
    let shown = Announcement {
        acts: Some(offering),
        ..announcement()
    };
    let refused = pollster::block_on(bot().send(&http, &Step::Post, &shown, &landed())).unwrap();
    assert!(
        matches!(&refused, Sent::Refused(why) if why.contains("a button is not one the vendor shows")),
        "{refused:?}"
    );
    assert_eq!(http.asked(), []);
}

#[test]
fn a_step_that_writes_is_asked_for_once_a_run() {
    for step in [
        Step::Post,
        Step::Chunk(1),
        edit(0),
        edit(1),
        Step::Pin,
        Step::Delete(1),
    ] {
        assert!(!asked(&bot(), &step, &in_two()).repeats(), "{step:?}");
    }
}

#[test]
fn a_request_names_its_credential_its_content_and_herald_in_that_order() {
    let names = |slack: &Slack| -> Vec<String> {
        asked(slack, &Step::Post, &announcement())
            .headers
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    };
    assert_eq!(
        names(&bot()),
        ["Authorization", "Content-Type", "User-Agent"]
    );
    assert_eq!(names(&webhook()), ["Content-Type", "User-Agent"]);
    let shown = asked(&webhook(), &Step::Post, &announcement());
    assert_eq!(shown.url.redacted(), "[REDACTED:HERALD_SLACK_WEBHOOK]");
    assert_eq!(
        shown.url.expose().as_str(),
        "https://hooks.slack.com/services/T0/B0/xyz"
    );
}

#[test]
fn a_failure_of_slack_s_own_or_a_limit_told_in_a_success_is_a_wait() {
    let waits = herald_core::Waits {
        outage: SignedDuration::from_secs(41),
        limited: SignedDuration::from_secs(43),
    };
    for (error, wait) in [
        ("fatal_error", waits.outage),
        ("internal_error", waits.outage),
        ("request_timeout", waits.outage),
        ("service_unavailable", waits.outage),
        ("ratelimited", waits.limited),
    ] {
        let said = json!({ "ok": false, "error": error }).to_string();
        for step in [Step::Post, edit(0), Step::Pin, Step::Delete(1)] {
            assert_eq!(
                told(&bot().waiting(waits), &step, 200, &said),
                Sent::RetryAfter(wait),
                "{error} {step:?}"
            );
        }
    }
}

#[test]
fn a_limit_waits_as_long_as_any_header_of_it_says() {
    let mut headers = Headers::new();
    headers.add("RateLimit-Reset", lunarlight_secret::SecretText::plain("9"));
    let limited = Response::new(429, headers, b"{}".to_vec());
    let http = ScriptedHttp::new(vec![limited]);
    let told = pollster::block_on(bot().send(&http, &Step::Post, &announcement(), &landed()));
    assert_eq!(
        told.unwrap(),
        Sent::RetryAfter(SignedDuration::from_secs(9))
    );
}

#[test]
fn a_credential_in_what_slack_says_of_a_refusal_is_withheld() {
    let credential = "a".repeat(40);
    let said = format!("no post for https://ada:{credential}@example.org");
    for slack in [bot(), webhook()] {
        let Sent::Refused(refusal) = told(&slack, &Step::Post, 400, &said) else {
            panic!("a 400 is a refusal");
        };
        assert!(
            refusal.starts_with("Slack refused it with 400: no post for")
                && !refusal.contains(&credential),
            "{refusal}"
        );
    }
}

#[test]
fn a_success_that_is_no_answer_of_slack_s_is_not_taken_as_a_post() {
    let unread = Sent::Refused("Slack's answer could not be read".to_owned());
    for body in [
        "<html>",
        "{}",
        r#"{"ts":"1793448000.000100"}"#,
        r#"{"ok":false}"#,
    ] {
        for step in [Step::Post, Step::Pin] {
            assert_eq!(told(&bot(), &step, 200, body), unread, "{body}");
        }
    }
    let unshaped = r#"{"ok":true,"ts":"soon"}"#;
    assert_eq!(
        told(&bot(), &Step::Post, 200, unshaped),
        Sent::Refused("Slack's answer holds no message timestamp".to_owned())
    );
    assert_eq!(
        told(&webhook(), &Step::Post, 200, "ok"),
        Sent::Landed(Facts::default())
    );
}

#[test]
fn a_post_slack_answers_at_any_length_is_recorded() {
    let answered = |echoed: usize, ok: bool| {
        let echo = "a".repeat(echoed);
        json!({ "ok": ok, "ts": POST, "message": { "text": echo } }).to_string()
    };
    let bare = answered(0, true).len();
    for echoed in [0, 65_536 - bare, 65_537 - bare, 300_000] {
        assert_eq!(
            told(&bot(), &Step::Post, 200, &answered(echoed, true)),
            Sent::Landed(sent(POST)),
            "{echoed}"
        );
    }
    let unread = Sent::Refused("Slack's answer could not be read".to_owned());
    for body in [answered(300_000, false), "a".repeat(300_000)] {
        assert_eq!(told(&bot(), &Step::Post, 200, &body), unread);
    }
}

#[test]
fn a_recorded_message_that_is_no_timestamp_of_slack_s_is_not_asked_for() {
    let http = ScriptedHttp::new(Vec::new());
    let refused = "Slack: an id is not one the vendor gives or writes";
    let odd = Entry::new(announcement().key)
        .landed(Step::Post, sent("soon"))
        .landed(Step::Chunk(1), sent("soon"));
    for step in [
        Step::Chunk(1),
        Step::Pin,
        Step::Unpin,
        edit(0),
        Step::Delete(1),
    ] {
        let told = pollster::block_on(bot().send(&http, &step, &in_two(), &odd)).unwrap();
        assert_eq!(told, Sent::Refused(refused.to_owned()), "{step:?}");
    }
    let remembering = Announcement {
        replaces: Some("soon".to_owned()),
        ..announcement()
    };
    let told = pollster::block_on(bot().send(&http, &Step::Unpin, &remembering, &landed()));
    assert_eq!(told.unwrap(), Sent::Refused(refused.to_owned()));
    assert_eq!(http.asked(), []);
}

#[test]
fn a_step_no_answer_came_to_is_not_recorded() {
    for step in [Step::Post, Step::Pin, Step::Unpin] {
        let http = ScriptedHttp::new(Vec::new());
        pollster::block_on(bot().send(&http, &step, &announcement(), &landed())).unwrap_err();
    }
}

#[test]
fn a_destination_s_symbols_are_written_and_checked_when_its_table_is_read() {
    let checked = |symbols: Value| {
        let table = json!({ "token": { "secret": "S" }, "symbols": symbols });
        let options: DestinationOptions = serde_json::from_value(table).unwrap();
        SlackKind::checked(options, &|_| Ok(String::new())).unwrap()
    };
    let (spelled, faults) = checked(json!({ "done": "✅", "bullet": "*" }));
    assert_eq!(faults, []);
    assert_eq!(bot().profile().symbols, Symbols::DEFAULT);
    let symbols = spelled.symbols.unwrap();
    let spelling = bot().spelling(symbols);
    assert_eq!(spelling.profile().symbols, symbols);
    let ticked = saying("- [x] done\n- more\n");
    let shown = |slack: &Slack| sections(&content(slack, &Step::Post, &ticked)).concat();
    assert_eq!(shown(&spelling), "* ✅ done\n* more");
    assert_eq!(shown(&bot()), "• ☑ done\n• more");
    assert_eq!(
        checked(json!({ "done": "x" })).1,
        [Fault::at(
            "symbols",
            "done or todo holds a character that could be read as markup or a word in a Slack post; give a symbol, such as \"☑\", or \"-\", \"*\", \"+\" or \"_\""
        )]
    );
}
