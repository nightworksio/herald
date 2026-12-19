//! A step sent as several messages: one to each recipient where a route says
//! `separately`, or one to `to` and `cc` and one to each blind copy, or one
//! naming its blind copies in a `Bcc` field, as `blind_copies` says; and a
//! step that fails after its first message, which sends nothing more and
//! names by place alone who received it and who missed it.

use herald_core::{Sent, Step};
use herald_dest_email::{Copying, Email, Gmail, Grant, List, Mailgun, Position, hosted};
use herald_ports::Unread;
use herald_testing::ScriptedHttp;
use jiff::SignedDuration;
use lunarlight_http::{Request, UnansweredKind};
use lunarlight_mail::Recipients;
use lunarlight_secret::Secret;
use serde_json::json;

use crate::common::{
    addressed, answer, body, email_through, json, mailbox, recipients, sent, token,
};

fn mailgun() -> Mailgun {
    Mailgun::new(
        hosted("eu").unwrap(),
        "mg.example.org",
        Secret::named("MAILGUN_API_KEY", ["key-", &"m".repeat(32)].concat()),
    )
}

fn gmail() -> Gmail {
    Gmail::new(Grant::Refresh {
        client_id: "client".to_owned(),
        client_secret: None,
        refresh_token: Secret::named("GMAIL_REFRESH_TOKEN", ["re", "fresh"].concat()),
    })
}

fn at(list: List, at: usize) -> Position {
    Position { list, at }
}

fn reaches(email: &Email) -> Vec<(Vec<Position>, bool)> {
    email
        .mailings()
        .iter()
        .map(|mailing| (mailing.reaches.clone(), mailing.blind))
        .collect()
}

fn landed() -> lunarlight_http::Response {
    json(200, &json!({ "id": "1" }))
}

/// The header of a message Gmail was sent, up to its first blank line.
fn head(request: &Request) -> String {
    let message = body(request);
    message.split("\r\n\r\n").next().unwrap().to_owned()
}

#[test]
fn each_way_of_copying_sends_each_recipient_the_messages_it_says() {
    let all = vec![
        at(List::To, 0),
        at(List::To, 1),
        at(List::Cc, 0),
        at(List::Bcc, 0),
    ];
    let together = email_through(mailgun());
    assert_eq!(reaches(&together), [(all.clone(), false)]);
    assert_eq!(
        reaches(&email_through(gmail()).copying(Copying::BlindNamed)),
        [(all.clone(), true)]
    );
    let alone: Vec<(Vec<Position>, bool)> = all.iter().map(|place| (vec![*place], false)).collect();
    assert_eq!(reaches(&together.copying(Copying::Separately)), alone);
    let mut alone_blind = alone;
    alone_blind[3].1 = true;
    assert_eq!(
        reaches(&email_through(gmail()).copying(Copying::Separately)),
        alone_blind
    );
    assert_eq!(
        reaches(&email_through(gmail()).copying(Copying::BlindApart)),
        [(all[..3].to_vec(), false), (vec![at(List::Bcc, 0)], true)]
    );
    let unblind =
        Recipients::new(vec![mailbox("team@example.org")], Vec::new(), Vec::new()).unwrap();
    assert_eq!(
        reaches(&Email::new(addressed(unblind), gmail()).copying(Copying::BlindApart)),
        [(vec![at(List::To, 0)], false)]
    );
    let blind_only = Recipients::new(
        Vec::new(),
        Vec::new(),
        vec![mailbox("a@example.org"), mailbox("b@example.org")],
    )
    .unwrap();
    assert_eq!(
        reaches(&Email::new(addressed(blind_only), gmail()).copying(Copying::BlindApart)),
        [
            (vec![at(List::Bcc, 0)], true),
            (vec![at(List::Bcc, 1)], true)
        ]
    );
    for (to, cc) in [
        (vec![mailbox("t@example.org")], Vec::new()),
        (Vec::new(), vec![mailbox("c@example.org")]),
    ] {
        let list = if to.is_empty() { List::Cc } else { List::To };
        let one_named = Recipients::new(to, cc, vec![mailbox("b@example.org")]).unwrap();
        assert_eq!(
            reaches(&Email::new(addressed(one_named), gmail()).copying(Copying::BlindApart)),
            [(vec![at(list, 0)], false), (vec![at(List::Bcc, 0)], true)]
        );
    }
    assert_eq!(at(List::Cc, 1).to_string(), "cc[1]");
    assert_eq!(
        [List::To, List::Cc, List::Bcc].map(|list| list.to_string()),
        ["to", "cc", "bcc"]
    );
}

#[test]
fn a_header_names_every_blind_copy_in_one_bcc_field() {
    let http = ScriptedHttp::new(vec![token(3600), landed()]);
    let email = email_through(gmail()).copying(Copying::BlindNamed);
    assert!(matches!(sent(&email, &http, &Step::Post), Sent::Landed(_)));
    let requests = http.requests();
    assert_eq!(requests.len(), 2);
    let head = head(&requests[1]);
    assert!(head.contains("\r\nBcc: <hidden@example.org>\r\n"), "{head}");
    assert!(
        head.contains("\r\nTo: \"Team\" <team@example.org>, <ops@example.org>\r\n"),
        "{head}"
    );
}

#[test]
fn blind_copies_apart_go_each_in_a_message_naming_it_alone() {
    let http = ScriptedHttp::new(vec![token(3600), landed(), landed()]);
    let email = email_through(gmail()).copying(Copying::BlindApart);
    assert!(matches!(sent(&email, &http, &Step::Post), Sent::Landed(_)));
    let requests = http.requests();
    assert_eq!(requests.len(), 3);
    let named = head(&requests[1]);
    assert!(named.contains("\r\nCc: <lead@example.org>\r\n"), "{named}");
    assert!(!named.contains("hidden@example.org"), "{named}");
    let blind = head(&requests[2]);
    assert!(
        blind.contains("\r\nBcc: <hidden@example.org>\r\n"),
        "{blind}"
    );
    for absent in ["\r\nTo:", "\r\nCc:", "team@", "lead@", "ops@"] {
        assert!(!blind.contains(absent), "{blind}");
    }
}

#[test]
fn separately_each_recipient_is_sent_a_message_naming_it_alone() {
    let http = ScriptedHttp::new((0..4).map(|_| landed()).collect());
    let email = email_through(mailgun()).copying(Copying::Separately);
    assert!(matches!(sent(&email, &http, &Step::Post), Sent::Landed(_)));
    let requests = http.requests();
    assert_eq!(requests.len(), 4);
    for (request, (address, field)) in requests.iter().zip([
        ("team@example.org", Some("To")),
        ("ops@example.org", Some("To")),
        ("lead@example.org", Some("Cc")),
        ("hidden@example.org", None),
    ]) {
        let form = body(request);
        assert_eq!(
            form.matches(&format!("\r\n\r\n{address}\r\n")).count(),
            1,
            "{form}"
        );
        assert_eq!(form.matches("name=\"to\"").count(), 1, "{form}");
        for other in ["team@", "ops@", "lead@", "hidden@"] {
            let count = form.matches(other).count();
            if address.starts_with(other) {
                assert_eq!(count, usize::from(field.is_some()) + 1, "{other} in {form}");
            } else {
                assert_eq!(count, 0, "{other} in {form}");
            }
        }
    }
}

#[test]
fn a_step_failing_after_its_first_message_sends_no_more_and_names_who_missed_it_by_place() {
    let email = email_through(mailgun()).copying(Copying::Separately);
    let refused = answer(
        400,
        &[("Content-Type", "application/json")],
        r#"{"message":"no"}"#,
    );
    let http = ScriptedHttp::new(vec![landed(), refused]);
    let Sent::Refused(why) = sent(&email, &http, &Step::Post) else {
        panic!("not refused");
    };
    assert_eq!(
        http.requests().len(),
        2,
        "nothing is sent after the failure"
    );
    assert!(
        why.starts_with(
            "the step stopped after 1 of its 4 messages, and sends no more: to[0] received it, \
             to[1], cc[0], bcc[0] missed it; Mailgun refused it with 400"
        ),
        "{why}"
    );
    for address in ["team@", "ops@", "lead@", "hidden@"] {
        assert!(!why.contains(address), "{why}");
    }
    let waited = ScriptedHttp::new(vec![
        landed(),
        landed(),
        answer(429, &[("Retry-After", "3")], ""),
    ]);
    let Sent::Refused(why) = sent(&email, &waited, &Step::Post) else {
        panic!("not refused");
    };
    assert!(
        why.ends_with(
            "to[0], to[1] received it, cc[0], bcc[0] missed it; its provider asked herald to wait 3s"
        ),
        "{why}"
    );
    let unanswered = ScriptedHttp::new(vec![landed()]);
    let Sent::Refused(why) = sent(&email, &unanswered, &Step::Post) else {
        panic!("not refused");
    };
    assert!(
        why.ends_with(
            "bcc[0] missed it; https://api.eu.mailgun.net/v3/mg.example.org/messages.mime did not answer in time: no answer is scripted"
        ),
        "{why}"
    );
}

#[test]
fn a_step_failing_at_its_first_message_is_answered_as_one_message_is() {
    let email = email_through(mailgun()).copying(Copying::Separately);
    let http = ScriptedHttp::new(vec![answer(429, &[("Retry-After", "5")], "")]);
    assert_eq!(
        sent(&email, &http, &Step::Post),
        Sent::RetryAfter(SignedDuration::from_secs(5))
    );
    assert_eq!(http.requests().len(), 1);
    let announcement = crate::common::announced();
    let entry = herald_core::Entry::new(announcement.key);
    let silent = ScriptedHttp::new(Vec::new());
    let failed = pollster::block_on(herald_kinds::Reach::send(
        &email,
        &silent,
        herald_kinds::Signing {
            streams: &herald_ports::Unstreamed,
            signer: &herald_testing::FakeSigner,
            now: crate::common::now(),
            clock: &herald_testing::FakeClock::at(crate::common::now()),
            timer: None,
        },
        &Step::Post,
        &announcement,
        &herald_core::Delivery::default(),
        &entry,
    ));
    assert!(
        matches!(&failed, Err(Unread::Unanswered(error)) if error.unanswered() == UnansweredKind::TimedOut),
        "{failed:?}"
    );
}

#[test]
fn a_blind_copy_no_field_names_is_never_sent_where_fields_alone_carry_recipients() {
    let http = ScriptedHttp::new(Vec::new());
    let Sent::Refused(why) = sent(&email_through(gmail()), &http, &Step::Post) else {
        panic!("not refused");
    };
    assert!(why.contains("blind_copies"), "{why}");
    assert_eq!(http.requests().len(), 0);
}

#[test]
fn an_oversized_message_of_any_copy_sends_none() {
    let mut addressing = addressed(recipients());
    addressing.most = 300;
    let email = Email::new(addressing, mailgun()).copying(Copying::Separately);
    let http = ScriptedHttp::new(Vec::new());
    assert!(matches!(sent(&email, &http, &Step::Post), Sent::Refused(_)));
    assert_eq!(http.requests().len(), 0);
}

fn sent_mentioning(email: &Email, http: &ScriptedHttp, mentioned: &[&str]) -> Sent {
    let announcement = herald_core::Announcement {
        mentioned: mentioned.iter().map(|&person| person.to_owned()).collect(),
        ..crate::common::announced()
    };
    let entry = herald_core::Entry::new(announcement.key);
    pollster::block_on(herald_kinds::Reach::send(
        email,
        http,
        herald_kinds::Signing {
            streams: &herald_ports::Unstreamed,
            signer: &herald_testing::FakeSigner,
            now: crate::common::now(),
            clock: &herald_testing::FakeClock::at(crate::common::now()),
            timer: None,
        },
        &Step::Post,
        &announcement,
        &herald_core::Delivery::default(),
        &entry,
    ))
    .unwrap()
}

#[test]
fn a_mentioned_person_is_mailed_a_message_naming_them_alone_after_the_route_s_recipients() {
    let email = Email::new(addressed(crate::common::named()), mailgun());
    let http = ScriptedHttp::new(vec![landed(), landed()]);
    assert!(matches!(
        sent_mentioning(&email, &http, &["dev@example.org"]),
        Sent::Landed(_)
    ));
    let requests = http.requests();
    assert_eq!(requests.len(), 2);
    assert!(!body(&requests[0]).contains("dev@example.org"));
    let mentioned = body(&requests[1]);
    assert_eq!(
        mentioned.matches("\r\n\r\ndev@example.org\r\n").count(),
        1,
        "{mentioned}"
    );
    for other in ["team@", "ops@", "lead@"] {
        assert!(!mentioned.contains(other), "{other} in {mentioned}");
    }
    let refused = answer(
        400,
        &[("Content-Type", "application/json")],
        r#"{"message":"no"}"#,
    );
    let failing = ScriptedHttp::new(vec![landed(), refused]);
    let Sent::Refused(why) = sent_mentioning(&email, &failing, &["dev@example.org"]) else {
        panic!("not refused");
    };
    assert!(
        why.contains("to[0], to[1], cc[0] received it, mentions.people[0] missed it"),
        "{why}"
    );
    assert!(!why.contains("dev@"), "{why}");
    let unmailed = ScriptedHttp::new(Vec::new());
    let Sent::Refused(why) = sent_mentioning(&email, &unmailed, &["not an address"]) else {
        panic!("not refused");
    };
    assert!(
        why.starts_with("the person mentions.people names cannot be mailed"),
        "{why}"
    );
    assert_eq!(unmailed.requests().len(), 0);
}
