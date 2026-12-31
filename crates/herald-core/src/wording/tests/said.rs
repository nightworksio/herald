//! Every sentence herald says of its own, as a member of a chat reads it.

use jiff::{SignedDuration, Timestamp};

use crate::interact::{Command, Doing, Said, Unchosen};
use crate::offer::{OFFER_BYTES, OfferId, Offered, Unbound, Verb};
use crate::wording::Wording;

const ENDS: Timestamp = Timestamp::constant(1_793_620_800, 0);

fn id() -> OfferId {
    OfferId::drawn([7; OFFER_BYTES])
}

fn doing(verb: Verb, head: Option<&str>) -> Doing {
    Doing {
        verb,
        repository: "o/r_s".to_owned(),
        number: 12345,
        head: head.map(str::to_owned),
        job: Some("te*st".to_owned()),
        snoozes: Some(SignedDuration::from_hours(72)),
    }
}

#[test]
fn each_answer_to_a_command_reads_as_it_always_did() {
    let project = || "a_b".to_owned();
    for (said, reads) in [
        (
            Said::Subscribed(project()),
            "You will be mentioned when a\\_b announces a release.",
        ),
        (
            Said::AlreadySubscribed(project()),
            "You are already mentioned when a\\_b announces a release.",
        ),
        (
            Said::Unsubscribed(project()),
            "You will no longer be mentioned when a\\_b announces a release.",
        ),
        (
            Said::NotSubscribed(project()),
            "You are not mentioned when a\\_b announces a release.",
        ),
        (
            Said::Unoffered(project()),
            "Subscribing to a\\_b is not offered here.",
        ),
        (
            Said::Unchosen(Unchosen::Nothing),
            "Nothing has been announced here yet.",
        ),
        (
            Said::Unchosen(Unchosen::Many(vec![project(), "c".to_owned()])),
            "More than one project is announced here; name one of a\\_b, c.",
        ),
        (
            Said::Unchosen(Unchosen::Unknown {
                named: "x*".to_owned(),
                known: vec![project(), "c".to_owned()],
            }),
            "x\\* is not announced here; name one of a\\_b, c.",
        ),
        (
            Said::Disabled(Command::Latest),
            "The command latest is not answered here.",
        ),
        (
            Said::Unavailable,
            "herald could not answer just now; try again later.",
        ),
    ] {
        assert_eq!(Wording::default().say(&said), reads);
    }
}

#[test]
fn each_answer_to_a_press_reads_as_it_always_did() {
    for (said, reads) in [
        (
            Said::Review {
                repository: "o/r_s".to_owned(),
                number: 12345,
                page: "https://forge.example/o/r_s/pull/12345".to_owned(),
            },
            "Review [o\\/r\\_s#12345](https://forge.example/o/r_s/pull/12345) on its forge.",
        ),
        (
            Said::Unpeopled("git_hub".to_owned()),
            "herald does not know who you are on git\\_hub; ask the operator to add you.",
        ),
        (
            Said::Unpressed(Unbound::Unknown),
            "This button does nothing now: herald keeps no offer for this button.",
        ),
        (
            Said::Unpressed(Unbound::Destination),
            "This button does nothing now: the button was pressed on another destination than its post's.",
        ),
        (
            Said::Unpressed(Unbound::Workspace),
            "This button does nothing now: the button was pressed in another workspace than its post's.",
        ),
        (
            Said::Unpressed(Unbound::Post),
            "This button does nothing now: the button was pressed on another post than the one it was offered on.",
        ),
        (
            Said::Unpressed(Unbound::Expired),
            "This button does nothing now: the offer has ended.",
        ),
        (
            Said::SigningIn {
                doing: None,
                page: "https://forge.example/device".to_owned(),
                code: "AB-CD".to_owned(),
                lasts: SignedDuration::from_mins(15),
            },
            "Sign in at https://forge.example/device with the code AB\\-CD within 15 minutes, then press Done.",
        ),
        (
            Said::SigningIn {
                doing: Some(doing(Verb::Queue, None)),
                page: "https://forge.example/device".to_owned(),
                code: "AB-CD".to_owned(),
                lasts: SignedDuration::from_mins(15),
            },
            "o\\/r\\_s#12345: herald will add it to the merge queue. Sign in at https://forge.example/device with the code AB\\-CD within 15 minutes, then press Done.",
        ),
        (
            Said::Unfinished,
            "You have not finished signing in yet; finish, then press Done again.",
        ),
        (
            Said::Unsigned,
            "No sign-in of yours is in hand; press the post's button again.",
        ),
        (
            Said::Differs("a_b".to_owned()),
            "You signed in as a\\_b, not as the person herald knows you as; nothing was done.",
        ),
        (
            Said::InHand,
            "This was pressed already, and its work is in hand.",
        ),
        (
            Said::Refused("it *failed*".to_owned()),
            "Nothing was done: it \\*failed\\*.",
        ),
        (
            Said::Unowned(vec!["a_b".to_owned(), "c".to_owned()]),
            "GitLab named a\\_b\\, c as approving with your stored token, not you, so herald deleted it; revoke it at GitLab and hand over one of your own.",
        ),
        (
            Said::TokenEnds(ENDS),
            "Your stored Approve token ends at 2026-11-02T12:00:00Z; hand over a new one before then.",
        ),
    ] {
        assert_eq!(Wording::default().say(&said), reads);
    }
}

#[test]
fn each_verb_is_labelled_said_ahead_and_said_done_as_it_always_was() {
    let head = Some("0123456789abcdef");
    for (verb, label, ahead, done) in [
        (
            Verb::Rerun,
            "Re-run",
            "o\\/r\\_s#12345 at 0123456: herald will re-run its failed job te\\*st once.",
            "The job te\\*st of o\\/r\\_s#12345 is re-run.",
        ),
        (
            Verb::Queue,
            "Queue",
            "o\\/r\\_s#12345 at 0123456: herald will add it to the merge queue.",
            "o\\/r\\_s#12345 is queued: the merge queue takes it in at its next read.",
        ),
        (
            Verb::Dequeue,
            "Dequeue",
            "o\\/r\\_s#12345 at 0123456: herald will take it out of the merge queue.",
            "o\\/r\\_s#12345 is dequeued: the merge queue takes it out at its next read.",
        ),
        (
            Verb::Snooze,
            "Snooze 3 days",
            "o\\/r\\_s#12345 at 0123456: herald will snooze its nudges for 3 days.",
            "The nudges of o\\/r\\_s#12345 are snoozed until 2026-11-02T12:00:00Z.",
        ),
        (
            Verb::Review,
            "Review",
            "o\\/r\\_s#12345 at 0123456: herald will approve it in your name.",
            "o\\/r\\_s#12345 is approved in your name.",
        ),
    ] {
        let wording = Wording::default();
        let offered = Offered {
            verb,
            id: id(),
            snoozes: Some(SignedDuration::from_hours(72)),
        };
        assert_eq!(wording.label(&offered), label);
        assert_eq!(wording.say(&Said::Confirming(doing(verb, head))), ahead);
        assert_eq!(
            wording.say(&Said::Done(doing(verb, head), Some(ENDS))),
            done
        );
        assert_eq!(
            wording.told(&doing(verb, head), Some(ENDS), None),
            format!("{done} Pressed by a maintainer.")
        );
        assert_eq!(
            wording.told(&doing(verb, head), Some(ENDS), Some("a_b")),
            format!("{done} Pressed by a\\_b.")
        );
    }
    assert_eq!(
        Wording::default().acting(&doing(Verb::Queue, None), str::to_owned),
        "o/r_s#12345: herald will add it to the merge queue."
    );
}

#[test]
fn a_token_is_asked_for_with_each_permission_herald_reads_it_with() {
    for (whose, expiry, permissions) in [
        (false, false, ""),
        (true, false, ", User: Read"),
        (false, true, ", Personal Access Token: Read"),
        (true, true, ", User: Read, Personal Access Token: Read"),
    ] {
        let page = Wording::default().say(&Said::HandOverPage {
            source: "s_1".to_owned(),
            page: "https://herald.example/t".to_owned(),
            until: ENDS,
            expiry,
            whose,
        });
        assert_eq!(
            page,
            format!(
                "herald holds no Approve token of yours for s\\_1. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose{permissions}, and give it at https://herald.example/t, which takes one token until 2026-11-02T12:00:00Z; never send it in chat. Then press Review again."
            )
        );
        let operator = Wording::default().say(&Said::HandOverOperator {
            source: "s_1".to_owned(),
            person: "p_1".to_owned(),
            expiry,
            whose,
        });
        assert_eq!(
            operator,
            format!(
                "herald holds no Approve token of yours for s\\_1. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose{permissions}, and ask the operator to store it with herald approve-token store --source s\\_1 --person p\\_1; never send it in chat."
            )
        );
    }
}

#[test]
fn a_length_of_time_has_a_singular_and_a_plural_for_each_unit() {
    const HOUR: i64 = 60;
    for (minutes, reads) in [
        (24 * 7 * HOUR, "Snooze a week"),
        (24 * 14 * HOUR, "Snooze 2 weeks"),
        (24 * HOUR, "Snooze a day"),
        (24 * 3 * HOUR, "Snooze 3 days"),
        (HOUR, "Snooze an hour"),
        (5 * HOUR, "Snooze 5 hours"),
        (1, "Snooze a minute"),
        (90, "Snooze 90 minutes"),
    ] {
        let offered = Offered {
            verb: Verb::Snooze,
            id: id(),
            snoozes: Some(SignedDuration::from_mins(minutes)),
        };
        assert_eq!(Wording::default().label(&offered), reads);
    }
}

#[test]
fn a_test_message_and_how_a_button_is_pressed_by_a_reply_read_as_they_always_did() {
    let wording = Wording::default();
    assert_eq!(
        wording.test("r_1"),
        (
            "herald test message".to_owned(),
            "herald doctor --post sent this to check that the route r\\_1 reaches here. It announces nothing.".to_owned()
        )
    );
    assert_eq!(
        wording.act_commands(&["!a_b".to_owned(), "!c".to_owned()]),
        "To act on it, reply to this post with \\!a\\_b, \\!c."
    );
    assert_eq!(
        wording.reply_button("Re-run", "!a_b"),
        "To press Re\\-run, reply to this message with \\!a\\_b."
    );
}
