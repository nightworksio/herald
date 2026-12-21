//! How many messages an announcement is posted in, what each holds, and the
//! transaction each step is taken under.

use herald_core::{
    Announcement, Delivery, Entry, Facts, MentionStyle, Room, Sent, Step, Symbols, Title, chunk,
};
use herald_dest_matrix::{DestinationOptions, MARKUP, Matrix, MatrixKind, RouteOptions, profile};
use herald_kinds::{DestinationKind, Fault, Reached};
use herald_testing::ScriptedHttp;
use herald_testing::sample::{self, announcement};
use lunarlight_http::Request;
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use crate::{FILLING, announced};

const POST: &str = "$post";
const REPLY: &str = "$reply";
/// The most bytes a homeserver takes an event of.
const EVENT: usize = 65_536;
/// Where a homeserver's client-server API holds the sample room.
const PLACE: &str = "https://matrix.example/_matrix/client/v3/rooms/%21abcdefg%3Amatrix.example";
/// The sample announcement's key.
const KEY: &str = "da765393824b2f92d4e0df694048a62b994615c2ca027d5a69263e41b6828159";

fn routed(room: &str) -> Matrix {
    Matrix::new(
        "https://matrix.example/",
        Secret::named("HERALD_MATRIX_TOKEN", "test-token"),
        RouteOptions {
            room: room.to_owned(),
        },
    )
}

fn matrix() -> Matrix {
    routed("!abcdefg:matrix.example")
}

fn in_two() -> Announcement {
    sample::in_two(FILLING)
}

fn sent(id: &str) -> Facts {
    Facts {
        message: Some(id.to_owned()),
        ..Facts::default()
    }
}

/// The sample's record once `messages` of it landed.
fn landed(messages: u32) -> Entry {
    (1..messages).fold(
        Entry::new(announcement().key).landed(Step::Post, sent(POST)),
        |entry, index| entry.landed(Step::Chunk(index), sent(REPLY)),
    )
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

fn parts(matrix: &Matrix, shown: &Announcement) -> u32 {
    Reached::new(matrix.clone()).parts(shown, &Delivery::default())
}

fn asked(matrix: &Matrix, step: &Step, shown: &Announcement) -> Request {
    matrix.request(step, shown, &landed(9)).unwrap()
}

fn content(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

fn first(shown: &Announcement) -> Value {
    content(&asked(&matrix(), &Step::Post, shown))
}

fn users(count: usize) -> Vec<String> {
    (0..count)
        .map(|user| format!("@user{user:04}:matrix.example"))
        .collect()
}

/// Bodies of the shapes a release's notes take, most of them longer than a
/// first message, and some as long as each message may be.
fn bodies() -> Vec<String> {
    let link = format!("https://example.org/{}", "a".repeat(1_700));
    let table = "| `a_b` | reads *all* of [it](https://example.org/a_b) |\n".repeat(110);
    let code = "let a = b * c;\n".repeat(600);
    let mut bodies = vec![
        String::new(),
        "## Added\n\n- the gate\n".to_owned(),
        "a title\n===\n\n# One\n#### Four\n\ntext\n\n---\n\nmore\r\n".to_owned(),
        "word ".repeat(1_700),
        "one line\\\n".repeat(800),
        "- [x] an *item*, `code` and a [link](https://example.org/a_b)\n- [ ] ~~no~~\n".repeat(60),
        "1. an item\n   - nested *deep*\n     - and deeper\n".repeat(120),
        "> quoted **words** by @octocat\n>\n".repeat(200),
        "\u{e9}\u{1f600}\u{1f469}\u{200d}\u{1f467} \u{65e5}\u{672c}\u{8a9e}\u{3002} ".repeat(290),
        "\u{65e5}\u{672c}\u{8a9e}".repeat(950),
        format!("[a link]({link}) and <{link}>\n\n").repeat(3),
        "@octocat fixed #12 in https://github.com/o/r/pull/12 (_thanks_)\n".repeat(90),
        "a\\*b \\_c\\_ &amp; 5 * 3 * 2 <@123> <@&456> @everyone \"q\"\n".repeat(110),
        format!("| Name | What it does |\n| --- | --- |\n{table}"),
        format!("before\n\n```rust\n{code}```\n\nafter\n"),
        "[pill](https://matrix.to/#/@a:b) ![image](https://example.org/i.png) <b>html</b>\n"
            .to_owned(),
        "[mail](mailto:a@b.example) [rel](/a/b) <https://example.org/@x?a=1&b=2#c>\n".to_owned(),
    ];
    bodies.extend([FILLING, FILLING + 1].map(|letters| "a".repeat(letters)));
    bodies.extend(["\\\"", "\u{1}\u{7f}", "<&>"].map(|escaped| escaped.repeat(3_000)));
    bodies
}

#[test]
fn every_message_holds_the_part_herald_s_own_cut_gives_it() {
    let limits = profile().limits;
    let room = Room {
        measure: profile().measure,
        first: limits.text,
        rest: limits.followup,
    };
    let title = "📦 php-mutation-gate v0.1.0";
    for markdown in bodies() {
        let shown = Announcement {
            markdown,
            link: None,
            ..announcement()
        };
        let own = chunk(&shown.markdown, MARKUP, room);
        let about: String = shown.markdown.chars().take(60).collect();
        let matrix = matrix();
        let parts = parts(&matrix, &shown);
        assert_eq!(parts, u32::try_from(own.len()).unwrap().max(1), "{about:?}");
        for (index, part) in (0..parts).zip(&own) {
            let content = content(&asked(&matrix, &step(index), &shown));
            let html = part.html().unwrap_or_default();
            let (body, html) = match index {
                0 if part.body().is_empty() => (title.to_owned(), format!("<h4>{title}</h4>")),
                0 => (
                    format!("{title}\n\n{}", part.body()),
                    format!("<h4>{title}</h4>\n{html}"),
                ),
                _ => (part.body().to_owned(), html.to_owned()),
            };
            assert_eq!(content["body"], json!(body), "{about:?} {index}");
            assert_eq!(content["formatted_body"], json!(html), "{about:?} {index}");
        }
    }
}

#[test]
fn each_step_is_taken_under_the_transaction_a_released_herald_takes_it_under() {
    let at = jiff::Timestamp::from_second(1_000).unwrap();
    let mentioning = Announcement {
        mentioned_after: vec![users(1)],
        ..in_two()
    };
    let message = format!("{PLACE}/send/m.room.message");
    let entry = landed(3).attempted(edit(1), at);
    for (step, url) in [
        (Step::Post, format!("{message}/{KEY}")),
        (Step::Chunk(1), format!("{message}/{KEY}.1")),
        (Step::Chunk(2), format!("{message}/{KEY}.2")),
        (edit(0), format!("{message}/{KEY}.r2.0")),
        (edit(1), format!("{message}/{KEY}.r2.1.1000")),
        (edit(2), format!("{message}/{KEY}.r2.2")),
        (Step::Pin, format!("{PLACE}/state/m.room.pinned_events")),
        (Step::Unpin, format!("{PLACE}/state/m.room.pinned_events")),
    ] {
        let request = matrix().request(&step, &mentioning, &entry).unwrap();
        assert_eq!(request.url.expose().as_str(), url, "{step:?}");
    }
}

#[test]
fn a_step_that_writes_is_asked_for_once_a_run() {
    let mentioning = Announcement {
        mentioned_after: vec![users(1)],
        ..in_two()
    };
    for step in [
        Step::Post,
        Step::Chunk(1),
        Step::Chunk(2),
        edit(0),
        edit(2),
        Step::Delete(1),
    ] {
        assert!(!asked(&matrix(), &step, &mentioning).repeats(), "{step:?}");
    }
}

#[test]
fn an_edit_of_a_revision_no_transaction_can_name_is_not_sent() {
    let spaced = Step::Edit {
        revision: "r\u{e9}".to_owned(),
        part: 0,
    };
    let refused = matrix().request(&spaced, &announcement(), &landed(1));
    assert!(
        matches!(refused, Err(herald_dest_matrix::Untaken::Unwritten(_))),
        "{refused:?}"
    );
}

#[test]
fn users_past_what_the_post_holds_are_mentioned_after_its_text() {
    let MentionStyle::Users(room) = profile().features.mentions else {
        panic!("Matrix mentions users");
    };
    let everyone = users(400);
    let mut spread = room.spread(everyone.clone()).into_iter();
    let shown = Announcement {
        mentioned: spread.next().unwrap(),
        mentioned_after: spread.collect(),
        ..in_two()
    };
    assert_eq!(shown.mentioned_after.len(), 1);
    let matrix = matrix();
    assert_eq!(parts(&matrix, &shown), 3);
    let mut mentioned = Vec::new();
    for index in 0..3 {
        let posted = asked(&matrix, &step(index), &shown);
        assert!(posted.body.len() <= EVENT, "{index}");
        let content = content(&posted);
        let named: Vec<String> =
            serde_json::from_value(content["m.mentions"]["user_ids"].clone()).unwrap_or_default();
        let html = content["formatted_body"].as_str().unwrap();
        for user in &named {
            assert!(html.contains(&format!(
                "<a href=\"https://matrix.to/#/{user}\">{user}</a>"
            )));
        }
        mentioned.extend(named);
    }
    assert_eq!(mentioned, everyone);
    let past = matrix.request(&Step::Chunk(3), &shown, &landed(3));
    assert_eq!(
        past.unwrap_err().to_string(),
        "Matrix: the thread has no message of that index"
    );
}

#[test]
fn an_edit_of_a_message_that_mentions_users_alone_replaces_it_and_pings_no_one_again() {
    let shown = Announcement {
        mentioned_after: vec![users(2)],
        ..announcement()
    };
    let named = "@user0000:matrix.example @user0001:matrix.example";
    let pills = "<p><a href=\"https://matrix.to/#/@user0000:matrix.example\">@user0000:matrix.example</a> <a href=\"https://matrix.to/#/@user0001:matrix.example\">@user0001:matrix.example</a></p>";
    assert_eq!(
        content(&asked(&matrix(), &edit(1), &shown)),
        json!({
            "msgtype": "m.text",
            "body": format!("* {named}"),
            "format": "org.matrix.custom.html",
            "formatted_body": format!("* {pills}"),
            "m.mentions": {},
            "m.new_content": {
                "msgtype": "m.text",
                "body": named,
                "format": "org.matrix.custom.html",
                "formatted_body": pills,
                "m.mentions": { "user_ids": users(2) },
            },
            "m.relates_to": { "rel_type": "m.replace", "event_id": REPLY },
        })
    );
    assert_eq!(
        content(&asked(&matrix(), &Step::Chunk(1), &shown)),
        json!({
            "msgtype": "m.text",
            "body": named,
            "format": "org.matrix.custom.html",
            "formatted_body": pills,
            "m.mentions": { "user_ids": users(2) },
            "m.relates_to": {
                "rel_type": "m.thread",
                "event_id": POST,
                "is_falling_back": true,
                "m.in_reply_to": { "event_id": POST },
            },
        })
    );
}

#[test]
fn an_edit_an_event_has_no_room_for_twice_falls_back_to_its_mark_alone() {
    let mentioning = |count| Announcement {
        mentioned_after: vec![users(count)],
        ..announcement()
    };
    let bytes = |count, event: usize| {
        let entry = landed(1).landed(Step::Chunk(1), sent(&format!("${}", "e".repeat(event))));
        let request = matrix()
            .request(&edit(1), &mentioning(count), &entry)
            .unwrap();
        (request.body.len(), content(&request))
    };
    let room = EVENT - 8_192;
    let count = (1..400)
        .rev()
        .find(|count| bytes(*count, 1).1.get("format").is_some())
        .unwrap();
    let (fullest, whole) = (1..255)
        .map(|event| bytes(count, event))
        .find(|(length, _)| *length >= room)
        .unwrap();
    assert_eq!(fullest, room);
    let html = whole["formatted_body"].as_str().unwrap();
    assert!(html.starts_with("* <p>"), "{html}");
    let (shortened, edit) = bytes(400, 1);
    assert!(shortened <= room, "{shortened}");
    assert_eq!(edit["body"], json!("* "));
    assert_eq!(edit.get("formatted_body"), None);
    assert_eq!(
        edit["m.new_content"]["m.mentions"],
        json!({ "user_ids": users(400) })
    );
}

#[test]
fn a_user_named_twice_is_mentioned_once_and_one_whose_id_is_too_long_never() {
    let named = |letters: usize| format!("@{}:e", "a".repeat(letters));
    let shown = Announcement {
        mentioned: vec![
            named(252),
            named(253),
            "@ana:e".to_owned(),
            "@ana:e".to_owned(),
        ],
        ..announcement()
    };
    assert_eq!(
        first(&shown)["m.mentions"],
        json!({ "user_ids": [named(252), "@ana:e"] })
    );
}

#[test]
fn a_title_is_shown_on_one_line_and_a_blank_one_as_the_project() {
    for (title, shown) in [
        ("  two   spaces ", "two spaces"),
        ("a\tb", "a b"),
        (" ", "php-mutation-gate"),
    ] {
        let titled = Announcement {
            title: Title::new(title),
            markdown: String::new(),
            link: None,
            ..announcement()
        };
        let content = first(&titled);
        assert_eq!(content["body"], json!(shown));
        assert_eq!(
            content["formatted_body"],
            json!(format!("<h4>{shown}</h4>"))
        );
    }
}

#[test]
fn a_post_shows_its_link_as_the_address_it_leads_to() {
    for (link, address) in [
        (
            "https://github.com/o/r/pull/7#c",
            "https://github.com/o/r/pull/7",
        ),
        (
            "https://example.org/r?v=%2F(a)",
            "https://example.org/r?v=%2F%28a%29",
        ),
        ("HTTPS://example.org/a b", "https://example.org/a%20b"),
        ("https://example.org/a\"b", "https://example.org/a%22b"),
    ] {
        let shown = Announcement {
            link: Some(link.to_owned()),
            ..announcement()
        };
        let content = first(&shown);
        let marked = shown.marks.on(address);
        let body = content["body"].as_str().unwrap();
        assert!(body.ends_with(&format!("\n\n{marked}")), "{body}");
        let html = content["formatted_body"].as_str().unwrap();
        let seen = marked.replace('#', "#\u{200b}");
        assert!(
            html.ends_with(&format!("\n<p><a href=\"{marked}\">{seen}</a></p>")),
            "{html}"
        );
    }
}

#[test]
fn a_post_leading_to_no_web_address_is_not_sent() {
    let shown = Announcement {
        link: Some("mailto:a@example.org".to_owned()),
        ..announcement()
    };
    let http = ScriptedHttp::new(Vec::new());
    let sent = pollster::block_on(matrix().send(&http, &Step::Post, &shown, &landed(1))).unwrap();
    assert!(
        matches!(&sent, Sent::Refused(why) if why.contains("link")),
        "{sent:?}"
    );
}

#[test]
fn a_room_that_names_nothing_counts_one_message_and_those_mentioning_after_it() {
    let mentioning = Announcement {
        mentioned_after: vec![users(1), users(1)],
        ..in_two()
    };
    assert_eq!(parts(&matrix(), &mentioning), 4);
    assert_eq!(parts(&routed(".."), &mentioning), 3);
    assert_eq!(parts(&routed(".."), &in_two()), 1);
}

#[test]
fn a_destination_s_symbols_are_written_and_checked_when_its_table_is_read() {
    let checked = |symbols: Value| {
        let table = json!({
            "homeserver": "https://matrix.example",
            "token": { "secret": "S" },
            "symbols": symbols,
        });
        let options: DestinationOptions = serde_json::from_value(table).unwrap();
        MatrixKind::checked(options, &|_| Ok(String::new())).unwrap()
    };
    let (spelled, faults) = checked(json!({ "done": "✅" }));
    assert_eq!(faults, []);
    assert_eq!(matrix().profile().symbols, Symbols::DEFAULT);
    let symbols = spelled.symbols.unwrap();
    let spelling = matrix().spelling(symbols);
    assert_eq!(spelling.profile().symbols, symbols);
    let ticked = Announcement {
        markdown: "- [x] done\n".to_owned(),
        ..announcement()
    };
    let body = |matrix: &Matrix| {
        let content = content(&asked(matrix, &Step::Post, &ticked));
        content["body"].as_str().unwrap().to_owned()
    };
    assert!(body(&spelling).contains('✅'));
    assert!(!body(&matrix()).contains('✅'));
    assert_eq!(
        checked(json!({ "done": "x" })).1,
        [Fault::at(
            "symbols",
            "done or todo holds a character that could be read as markup or a word in a Matrix post; give a symbol, such as \"☑\", or \"-\", \"*\", \"+\" or \"_\""
        )]
    );
}

#[test]
fn an_edit_replaces_a_message_with_what_its_step_posts() {
    for part in [0, 1] {
        let edit = edit(part);
        let shown = announced(&edit);
        let mut posted = content(&asked(&matrix(), &step(part), &shown));
        posted.as_object_mut().unwrap().remove("m.relates_to");
        let edited = content(&asked(&matrix(), &edit, &shown));
        assert_eq!(edited["m.new_content"], posted);
        assert_eq!(edited["m.mentions"], json!({}));
    }
}
