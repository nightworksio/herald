use herald_core::{Acts, Confirm, OFFER_BYTES, OFFER_LASTS, OfferId, Offered, Verb};
use herald_testing::sample;

use super::*;

const MEMBER: &str = "7faf8ab2-3d56-4244-b585-20c8a42ed2b8";

fn offered() -> Offered {
    Offered {
        verb: Verb::Review,
        id: OfferId::drawn([2; OFFER_BYTES]),
        snoozes: None,
    }
}

fn acting_on() -> Announcement {
    Announcement {
        acts: Some(Acts {
            target: herald_core::Target {
                host: "github.com".to_owned(),
                repository: "acme/widget".to_owned(),
                number: 7,
                head: None,
                page: "https://github.com/acme/widget/pull/7/files".to_owned(),
                source: None,
                rule: None,
                job: None,
            },
            offered: vec![offered()],
            lasts: OFFER_LASTS,
            confirm: Confirm::SignIn,
        }),
        ..sample::announcement()
    }
}

#[test]
fn a_message_is_measured_in_bytes_of_utf_16() {
    let ascii = "a".repeat(10);
    assert_eq!(fitted(ascii.clone(), 20), Ok(ascii.clone()));
    assert_eq!(
        fitted(ascii, 19),
        Err(format!(
            "the card is 20 bytes as UTF-16, more than the 19 {TEAMS} takes in a message"
        ))
    );
    let wide = "é😀".to_owned();
    assert_eq!(fitted(wide.clone(), 6), Ok(wide.clone()));
    assert!(fitted(wide, 5).is_err());
}

#[test]
fn a_bot_s_card_carries_a_button_that_acts_for_each_offer_after_the_subscribe_button() {
    let wording = Wording::default();
    let post = posted(
        &acting_on(),
        Offers {
            button: Some("Subscribe"),
            acting: Some(&wording),
            ..Offers::NONE
        },
    )
    .unwrap();
    let buttons: Vec<_> = post
        .buttons()
        .iter()
        .map(|button| (button.label(), button.id(), button.carries()))
        .collect();
    assert_eq!(
        buttons,
        [
            ("Release", None, None),
            ("Changelog", None, None),
            (
                "Subscribe",
                Some(SUBSCRIBE),
                Some(r#"{"project":"php-mutation-gate"}"#)
            ),
            ("Review", Some(offered().button().as_str()), None),
        ]
    );
    let hooked = posted(&acting_on(), Offers::NONE).unwrap();
    assert!(hooked.buttons().iter().all(|button| button.url().is_some()));
}

#[test]
fn the_buttons_that_act_keep_their_places_and_the_links_they_crowd_out_are_shown() {
    let links = 24;
    let announcement = Announcement {
        buttons: (0..links)
            .map(|n| herald_core::Button {
                name: format!("link_{n}"),
                label: None,
                url: format!("https://example.org/{n}"),
            })
            .collect(),
        ..acting_on()
    };
    let wording = Wording::default();
    let post = posted(
        &announcement,
        Offers {
            button: Some("Subscribe"),
            acting: Some(&wording),
            ..Offers::NONE
        },
    )
    .unwrap();
    assert_eq!(post.buttons().len(), MOST_BUTTONS);
    assert_eq!(post.buttons().last().unwrap().label(), "Review");
    assert_eq!(post.footer_text(), Some("<https://example.org/23>"));
}

#[test]
fn a_name_longer_than_a_mention_holds_is_mentioned_under_the_label() {
    let users = [MEMBER.to_owned()];
    let held = "a".repeat(MOST_MENTION_NAME_CHARS);
    assert_eq!(
        named(&users, ("subscriber", Some(&held))),
        [(MEMBER, held.clone())]
    );
    assert_eq!(
        named(&users, ("subscriber", Some(&format!("{held}a")))),
        [(MEMBER, "subscriber 1".to_owned())]
    );
}

#[test]
fn a_card_that_answers_a_press_acts_and_names_the_version_that_does() {
    let button = AnswerButton {
        label: "Done".to_owned(),
        id: "herald_done".to_owned(),
    };
    let card = pressed("Sign in.", &button);
    assert_eq!(card["version"], EXECUTING);
    assert_eq!(
        card["actions"],
        json!([{ "type": EXECUTE, "title": "Done", "verb": "herald_done" }])
    );
    let answered = answer("Said.");
    assert_eq!(answered["attachments"][0]["content"]["version"], VERSION);
}
