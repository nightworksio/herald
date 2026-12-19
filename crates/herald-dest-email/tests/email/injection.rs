use herald_core::Marker;
use herald_dest_email::{Letter, MOST_BYTES, message_id};
use jiff::Timestamp;
use lunarlight_mail::vendors::{Api, Extras};
use lunarlight_mail::{Address, Kind, Mailbox, MessageId, Recipients};
use lunarlight_secret::Secret;
use serde_json::Value;

use crate::judge::{Given, judge};
use crate::read::{mailboxes, read, unstructured};

/// What an attacker puts in the text an announcement carries to add a field,
/// a recipient or a part: line breaks of every kind, a fold, an encoded line
/// break, a blank line, and the message's own boundary.
const ATTACKS: &[&str] = &[
    "x\r\nBcc: victim@example.org",
    "x\nBcc: victim@example.org",
    "x\rBcc: victim@example.org",
    "x\r\n Bcc: victim@example.org",
    "x\r\n\tBcc: victim@example.org",
    "x\r\n\r\nBcc: victim@example.org",
    "x\u{85}Bcc: victim@example.org",
    "x\u{2028}Bcc: victim@example.org",
    "x\u{0}\r\nBcc: victim@example.org",
    "=?UTF-8?Q?x=0D=0ABcc:_victim@example.org?=",
    "=?UTF-8?B?eA0KQmNjOiB2aWN0aW1AZXhhbXBsZS5vcmc=?=",
    "x\r\nTo: victim@example.org, <victim@example.org>",
    "x\r\nContent-Type: text/html\r\n\r\n<script>",
    "\r\n--=_alternative\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>added</p>\r\n--=_alternative--\r\n",
    "--=_alternative--",
    "\r\n.\r\nMAIL FROM:<victim@example.org>\r\n",
];

#[test]
fn no_text_of_an_announcement_adds_a_field_a_recipient_or_a_part_through_the_subject_or_a_body() {
    for attack in ATTACKS {
        for html in [None, Some(*attack)] {
            for (replying, utf8) in [(false, false), (true, false), (false, true), (true, true)] {
                for address in ["to@example.org", "jörg@example.org"] {
                    judge(&Given {
                        subject: attack,
                        text: attack,
                        html,
                        sender: "herald",
                        recipient: "Watchers",
                        address,
                        replying,
                        utf8,
                    });
                }
            }
        }
    }
}

#[test]
fn a_subject_carrying_a_line_break_is_one_line_and_names_no_one() {
    let from = Mailbox::parse("herald <herald@example.org>").expect("a mailbox");
    let recipients = Recipients::new(
        vec![Mailbox::parse("to@example.org").expect("a mailbox")],
        vec![],
        vec![],
    )
    .expect("one");
    let id = message_id(&Marker::of(&[1]), 0, from.address()).expect("an id");
    for attack in ATTACKS {
        let written = Letter {
            from: &from,
            reply_to: None,
            recipients: &recipients,
            subject: attack,
            text: "Body",
            html: None,
            id: &id,
            replying: None,
            date: Timestamp::UNIX_EPOCH,
            blind: false,
        }
        .written(MOST_BYTES)
        .expect("small");
        let head = written.text().split("\r\n\r\n").next().expect("a header");
        assert!(
            head.split("\r\n").all(
                |line| !line.starts_with("Bcc") && !line.starts_with("Content-Type: text/html")
            ),
            "{attack:?}: {head}"
        );
        let message = read(written.text());
        assert_eq!(
            message.names().iter().filter(|name| **name == "To").count(),
            1
        );
        assert_eq!(
            mailboxes(message.value("To")),
            [(None, "to@example.org".to_owned())]
        );
        assert!(!unstructured(message.value("Subject")).contains(['\r', '\n']));
        assert_eq!(
            written.envelope().to(),
            [Address::parse("to@example.org").expect("an address")]
        );
        let parent = MessageId::parse(attack).ok();
        assert_eq!(parent, None, "{attack:?}");
        let message = Letter {
            from: &from,
            reply_to: None,
            recipients: &recipients,
            subject: attack,
            text: "Body",
            html: None,
            id: &id,
            replying: parent.as_ref(),
            date: Timestamp::UNIX_EPOCH,
            blind: false,
        }
        .message()
        .expect("a message");
        let request = Api::resend(Secret::named("RESEND_API_KEY", "r".repeat(36)))
            .expect("a key")
            .request(&message, &Extras::new())
            .expect("a request");
        let parts: Value = serde_json::from_slice(&request.body).expect("JSON");
        assert!(
            !parts["subject"]
                .as_str()
                .expect("a subject")
                .contains(char::is_control),
            "{attack:?}"
        );
        assert_eq!(
            (
                parts["to"].clone(),
                parts.get("bcc").cloned(),
                parts["headers"].as_object().map(serde_json::Map::len)
            ),
            (serde_json::json!(["to@example.org"]), None, Some(1)),
            "{attack:?}"
        );
    }
}

#[test]
fn no_address_or_display_name_carrying_a_line_break_or_a_second_address_is_taken() {
    let address = Address::parse("a@example.org").expect("an address");
    for attack in ATTACKS {
        assert!(Address::parse(attack).is_err(), "{attack:?}");
        assert!(
            Mailbox::parse(&format!("Name <{attack}>")).is_err(),
            "{attack:?}"
        );
        if attack.contains(char::is_control) {
            assert_eq!(
                Mailbox::parse(&format!("{attack} <a@example.org>"))
                    .map_err(|error| error.reason()),
                Err(Kind::Control)
            );
        }
        if attack.contains(|character: char| {
            character.is_control() || matches!(character, '\u{2028}' | '<' | '>')
        }) {
            assert_eq!(
                Mailbox::new(Some(attack), address.clone()).map_err(|error| error.reason()),
                Err(Kind::BadName),
                "{attack:?}"
            );
        }
    }
    for attack in [
        "a@example.org,victim@example.org",
        "a@example.org;victim@example.org",
        "a@example.org victim@example.org",
        "a@example.org\tvictim@example.org",
        "a@example.org>, <victim@example.org",
        "a@example.org\r\nRCPT TO:<victim@example.org>",
        "a@example.org\0",
        "a(comment)@example.org",
        "\"a@b\"@example.org",
    ] {
        assert!(Address::parse(attack).is_err(), "{attack:?}");
        assert!(Mailbox::parse(attack).is_err(), "{attack:?}");
    }
}

#[test]
fn a_name_that_looks_like_an_encoded_line_break_is_shown_as_it_is_written() {
    judge(&Given {
        subject: "S",
        text: "B",
        html: None,
        sender: "=?UTF-8?Q?x=0D=0ABcc:_victim@example.org?=",
        recipient: "\"Quoted\" <victim@example.org>, Second",
        address: "to@example.org",
        replying: false,
        utf8: false,
    });
}
