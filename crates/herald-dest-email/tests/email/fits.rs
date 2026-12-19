//! A part fits where the message each step of it sends, written whole, is
//! within the route's most bytes: the largest part that fits is sent, and
//! one byte more does not fit (ADR-0137).

use herald_core::{Candidate, Delivery, Entry, Marker, Marks, Sent, Step, Text};
use herald_dest_email::{Addressing, Copying, Email, Mailgun, hosted};
use herald_kinds::{Reach, Signing};
use herald_testing::{FakeSigner, ScriptedHttp};
use lunarlight_secret::Secret;
use serde_json::json;

use crate::common::{announced, json as answered, mailbox, now, recipients};

const MOST: usize = 8000;

fn email(copying: Copying) -> Email {
    Email::new(
        Addressing {
            from: mailbox("herald <releases@example.org>"),
            reply_to: None,
            recipients: recipients(),
            most: MOST,
        },
        Mailgun::new(
            hosted("us").unwrap(),
            "mg.example.org",
            Secret::named("MAILGUN_API_KEY", ["key-", &"m".repeat(32)].concat()),
        ),
    )
    .copying(copying)
}

fn text(length: usize) -> Text {
    let body: String = "Fixed the gate, and ünïcödé; "
        .chars()
        .cycle()
        .take(length)
        .collect();
    let html = format!("<p>{body}</p>");
    Text::from_parts(body, Some(html))
}

fn fits(email: &Email, marks: &Marks, (text, first): (&Text, bool)) -> bool {
    Reach::fits(
        email,
        Candidate {
            title: "📦 herald v0.2.0",
            marks,
            link: Some("https://example.org/releases/v0.2.0"),
            text,
            first,
        },
    )
}

/// The longest text of [`text`] that fits, as the first part where
/// `first`: none longer than [`MOST`] does.
fn longest(email: &Email, marks: &Marks, first: bool) -> usize {
    let (mut good, mut bad) = (0, MOST);
    while bad - good > 1 {
        let middle = good + (bad - good) / 2;
        if fits(email, marks, (&text(middle), first)) {
            good = middle;
        } else {
            bad = middle;
        }
    }
    good
}

fn sent(email: &Email, step: &Step, parts: Vec<Text>) -> Sent {
    let mut announcement = announced();
    announcement.title = herald_core::Title::new("📦 herald v0.2.0".to_owned());
    announcement.link = Some("https://example.org/releases/v0.2.0".to_owned());
    announcement.parts = parts;
    let entry = Entry::new(announcement.key);
    let http = ScriptedHttp::new(
        (0..4)
            .map(|_| answered(200, &json!({ "id": "<sent@mg.example.org>" })))
            .collect(),
    );
    pollster::block_on(Reach::send(
        email,
        &http,
        Signing {
            streams: &herald_ports::Unstreamed,
            signer: &FakeSigner,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: None,
        },
        step,
        &announcement,
        &Delivery::default(),
        &entry,
    ))
    .unwrap()
}

#[test]
fn the_longest_part_that_fits_is_sent_and_one_character_more_does_not_fit() {
    for copying in [Copying::Together, Copying::Separately, Copying::BlindNamed] {
        let email = email(copying);
        let marks = announced().marks;
        let first = longest(&email, &marks, true);
        let later = longest(&email, &marks, false);
        assert!(first > MOST / 5, "{copying:?}: {first}");
        assert!(later > MOST / 5, "{copying:?}: {later}");
        assert!(
            matches!(
                sent(&email, &Step::Post, vec![text(first), text(later)]),
                Sent::Landed(_)
            ),
            "{copying:?}"
        );
        assert!(
            matches!(
                sent(&email, &Step::Chunk(1), vec![text(first), text(later)]),
                Sent::Landed(_)
            ),
            "{copying:?}"
        );
        assert!(
            !fits(&email, &marks, (&text(first + 1), true)),
            "{copying:?}"
        );
        assert!(
            !fits(&email, &marks, (&text(later + 1), false)),
            "{copying:?}"
        );
        match sent(&email, &Step::Post, vec![text(first + 1)]) {
            Sent::Refused(why) => assert!(why.starts_with("the message would be"), "{why}"),
            other => panic!("{copying:?}: {other:?}"),
        }
    }
}

#[test]
fn an_announcement_whose_marker_writes_no_message_id_fits_nothing_and_is_refused() {
    let email = email(Copying::Together);
    let mut marks = announced().marks;
    marks.announcement = Marker::of(&[]);
    assert!(!fits(&email, &marks, (&text(10), true)));
    let mut announcement = announced();
    announcement.marks = marks;
    let entry = Entry::new(announcement.key);
    let http = ScriptedHttp::new(Vec::new());
    let sent = pollster::block_on(Reach::send(
        &email,
        &http,
        Signing {
            streams: &herald_ports::Unstreamed,
            signer: &FakeSigner,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: None,
        },
        &Step::Post,
        &announcement,
        &Delivery::default(),
        &entry,
    ))
    .unwrap();
    assert_eq!(
        sent,
        Sent::Refused("the message id is not a dot-atom, @ and a domain".to_owned())
    );
    assert_eq!(http.requests().len(), 0);
}
