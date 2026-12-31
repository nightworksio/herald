use std::collections::BTreeMap;

use super::*;
use crate::offer::Verb;

mod catalog;
mod said;

fn worded(pairs: &[(Phrase, &str)]) -> BTreeMap<Phrase, String> {
    pairs
        .iter()
        .map(|(phrase, text)| (*phrase, (*text).to_owned()))
        .collect()
}

#[test]
fn each_phrase_is_named_as_wording_writes_it() {
    for phrase in Phrase::ALL {
        let read: Phrase = serde_json::from_value(serde_json::json!(phrase.name())).unwrap();
        assert_eq!(read, phrase);
        assert_ne!(phrase.fixed(), Some(""));
    }
}

#[test]
fn herald_says_what_it_always_said_where_nothing_is_worded() {
    let wording = Wording::default();
    assert_eq!(
        wording.say(&Said::Subscribed("a*b".to_owned())),
        "You will be mentioned when a\\*b announces a release."
    );
    assert_eq!(
        wording.say(&Said::Unchosen(Unchosen::Unknown {
            named: "x".to_owned(),
            known: vec!["a".to_owned(), "b".to_owned()],
        })),
        "x is not announced here; name one of a, b."
    );
    assert_eq!(
        wording.say(&Said::Disabled(Command::Latest)),
        "The command latest is not answered here."
    );
    assert_eq!(
        Said::Unavailable.to_string(),
        wording.say(&Said::Unavailable)
    );
    assert_eq!(
        wording.say(&Said::TokenEnds(Timestamp::UNIX_EPOCH)),
        "Your stored Approve token ends at 1970-01-01T00:00:00Z; hand over a new one before then."
    );
    assert_eq!(wording.date(Timestamp::UNIX_EPOCH), "1970-01-01");
    assert_eq!(
        wording.describe(Command::Changelog),
        "Show the notes of what a project announced last"
    );
}

#[test]
fn a_worded_phrase_is_said_with_its_values_escaped() {
    let wording = Wording::of(Some(&worded(&[
        (
            Phrase::Subscribed,
            "Je krijgt een melding bij {{ project }}.",
        ),
        (Phrase::Many, "Kies uit {{ projects }}."),
        (Phrase::Date, "%d-%m-%Y"),
        (Phrase::DescribeLatest, "Toon de laatste"),
    ])));
    assert_eq!(
        wording.say(&Said::Subscribed("a_b".to_owned())),
        "Je krijgt een melding bij a\\_b."
    );
    assert_eq!(
        wording.say(&Said::Unchosen(Unchosen::Many(vec![
            "a".to_owned(),
            "b".to_owned()
        ]))),
        "Kies uit a, b."
    );
    assert_eq!(wording.date(Timestamp::UNIX_EPOCH), "01-01-1970");
    assert_eq!(wording.describe(Command::Latest), "Toon de laatste");
    assert_eq!(
        wording.say(&Said::Unsubscribed("p".to_owned())),
        "You will no longer be mentioned when p announces a release."
    );
}

#[test]
fn a_phrase_that_cannot_be_said_is_refused_and_one_that_fails_later_falls_back() {
    for (phrase, text, refused) in [
        (
            Phrase::Subscribed,
            "{{ project",
            "wording.subscribed is not a template",
        ),
        (
            Phrase::Date,
            "%Y-%",
            "wording.date is not a strftime pattern",
        ),
        (
            Phrase::DescribeShare,
            "",
            "wording.describe_share takes 1 to 100 characters",
        ),
    ] {
        let error = Wording::check(&worded(&[(phrase, text)])).unwrap_err();
        assert!(error.starts_with(refused), "{error}");
    }
    let long = "a".repeat(Phrase::DESCRIPTION + 1);
    assert!(Wording::check(&worded(&[(Phrase::DescribeGroup, long.as_str())])).is_err());
    let longest = "a".repeat(Phrase::LABEL);
    let longer = "a".repeat(Phrase::LABEL + 1);
    let most = format!("takes 1 to {} characters", Phrase::LABEL);
    for label in [
        Phrase::ReleaseLink,
        Phrase::ChangelogLink,
        Phrase::SubscribeButton,
    ] {
        assert_eq!(
            Wording::check(&worded(&[(label, longest.as_str())])),
            Ok(())
        );
        let error = Wording::check(&worded(&[(label, longer.as_str())])).unwrap_err();
        assert!(error.ends_with(&most), "{error}");
    }
    assert_eq!(
        Wording::check(&worded(&[(Phrase::Nothing, "Niets.")])),
        Ok(())
    );
    for label in [
        "abonnee",
        "Ab 2",
        "a.b-c",
        "é",
        &"a".repeat(Phrase::MENTIONED),
    ] {
        assert_eq!(
            Wording::check(&worded(&[(Phrase::Mentioned, label)])),
            Ok(()),
            "{label}"
        );
    }
    for (label, why) in [
        ("", "takes 1 to 32 characters"),
        (
            &"a".repeat(Phrase::MENTIONED + 1),
            "takes 1 to 32 characters",
        ),
        (" a", "takes letters, digits, spaces, . and - alone"),
        ("-a", "takes letters, digits, spaces, . and - alone"),
        ("a</at>", "takes letters, digits, spaces, . and - alone"),
        ("a{{ b }}", "takes letters, digits, spaces, . and - alone"),
        ("a\nb", "takes letters, digits, spaces, . and - alone"),
        ("a_b_", "takes letters, digits, spaces, . and - alone"),
        ("a&amp;", "takes letters, digits, spaces, . and - alone"),
    ] {
        let error = Wording::check(&worded(&[(Phrase::Mentioned, label)])).unwrap_err();
        assert!(error.ends_with(why), "{label}: {error}");
        assert!(error.starts_with("wording.mentioned "), "{error}");
    }
    assert_eq!(
        Wording::check(&worded(&[(Phrase::Date, "%d-%m-%Y")])),
        Ok(())
    );
    let failing = Wording::of(Some(&worded(&[(Phrase::Unavailable, "{{ 1 / 0 }}")])));
    assert_eq!(
        failing.say(&Said::Unavailable),
        Phrase::Unavailable.fixed().unwrap()
    );
}

#[test]
fn a_press_is_answered_and_a_mention_labelled_as_the_config_words_them() {
    let plain = Wording::default();
    assert_eq!(
        (plain.pressed(), plain.mentioned()),
        (
            "herald is on it; its answer follows in this conversation.".to_owned(),
            "subscriber"
        )
    );
    let worded = Wording::of(Some(&worded(&[
        (Phrase::Pressed, "{{ 'Bezig' | upper }}."),
        (Phrase::Mentioned, "abonnee"),
    ])));
    assert_eq!(
        (worded.pressed(), worded.mentioned()),
        ("BEZIG.".to_owned(), "abonnee")
    );
}

#[test]
fn a_phrase_is_rendered_with_herald_s_filters_and_within_its_sandbox() {
    let endless = "{% for i in range(9999) %}{% for j in range(9999) %}x{% endfor %}{% endfor %}";
    let wording = Wording::of(Some(&worded(&[
        (Phrase::Subscribed, "{{ project | upper }}"),
        (Phrase::Unavailable, endless),
    ])));
    assert_eq!(wording.say(&Said::Subscribed("p".to_owned())), "P");
    assert_eq!(
        wording.say(&Said::Unavailable),
        Phrase::Unavailable.fixed().unwrap()
    );
}

#[test]
fn the_test_message_names_its_route_as_herald_or_the_config_words_it() {
    assert_eq!(
        Wording::default().test("releases"),
        (
            "herald test message".to_owned(),
            "herald doctor --post sent this to check that the route releases reaches here. It announces nothing.".to_owned()
        )
    );
    let worded = Wording::of(Some(&worded(&[
        (Phrase::TestTitle, "Proefbericht"),
        (Phrase::TestBody, "Route {{ route }} werkt."),
    ])));
    assert_eq!(
        worded.test("a*b"),
        ("Proefbericht".to_owned(), "Route a\\*b werkt.".to_owned())
    );
}

#[test]
fn a_press_is_answered_with_its_review_page_or_why_it_does_nothing() {
    let wording = Wording::default();
    assert_eq!(
        wording.say(&Said::Review {
            repository: "acme/wid_get".to_owned(),
            number: 7,
            page: "https://github.com/acme/wid_get/pull/7/files".to_owned(),
        }),
        "Review [acme\\/wid\\_get#7](https://github.com/acme/wid_get/pull/7/files) on its forge."
    );
    assert_eq!(
        wording.say(&Said::Unpeopled("github.com".to_owned())),
        "herald does not know who you are on github\\.com; ask the operator to add you."
    );
    assert_eq!(
        wording.say(&Said::Unpressed(crate::Unbound::Expired)),
        "This button does nothing now: the offer has ended."
    );
    assert_eq!(wording.text(Phrase::ReviewButton), "Review");
    let worded = worded(&[(Phrase::ReviewButton, &"x".repeat(Phrase::LABEL + 1))]);
    assert_eq!(
        Wording::check(&worded),
        Err(format!(
            "wording.review_button takes 1 to {} characters",
            Phrase::LABEL
        ))
    );
}

fn doing(verb: Verb) -> Doing {
    Doing {
        verb,
        repository: "acme/wid_get".to_owned(),
        number: 7,
        head: Some("0123456789abcdef".to_owned()),
        job: Some("12".to_owned()),
        snoozes: Some(jiff::SignedDuration::from_hours(24)),
    }
}

#[test]
fn a_press_that_signs_in_names_what_it_will_do_and_what_it_did() {
    let wording = Wording::default();
    assert_eq!(
        wording.say(&Said::Confirming(doing(Verb::Rerun))),
        "acme\\/wid\\_get#7 at 0123456: herald will re-run its failed job 12 once."
    );
    assert_eq!(
        wording.acting(&doing(Verb::Snooze), str::to_owned),
        "acme/wid_get#7 at 0123456: herald will snooze its nudges for a day."
    );
    let headless = Doing {
        head: None,
        ..doing(Verb::Snooze)
    };
    assert_eq!(
        wording.acting(&headless, str::to_owned),
        "acme/wid_get#7: herald will snooze its nudges for a day."
    );
    let signing = |doing| Said::SigningIn {
        doing,
        page: "https://github.com/login/device".to_owned(),
        code: "WDJB-MJHT".to_owned(),
        lasts: jiff::SignedDuration::from_mins(15),
    };
    let sign_in = "Sign in at https://github.com/login/device with the code WDJB\\-MJHT within 15 minutes, then press Done.";
    assert_eq!(wording.say(&signing(None)), sign_in);
    assert_eq!(
        wording.say(&signing(Some(doing(Verb::Rerun)))),
        format!(
            "acme\\/wid\\_get#7 at 0123456: herald will re-run its failed job 12 once. {sign_in}"
        )
    );
    for (said, text) in [
        (
            Said::Unfinished,
            "You have not finished signing in yet; finish, then press Done again.",
        ),
        (
            Said::Unsigned,
            "No sign-in of yours is in hand; press the post's button again.",
        ),
        (
            Said::Differs("octo_cat".to_owned()),
            "You signed in as octo\\_cat, not as the person herald knows you as; nothing was done.",
        ),
        (
            Said::InHand,
            "This was pressed already, and its work is in hand.",
        ),
        (
            Said::Refused("no_role".to_owned()),
            "Nothing was done: no\\_role.",
        ),
        (
            Said::Done(doing(Verb::Rerun), None),
            "The job 12 of acme\\/wid\\_get#7 is re-run.",
        ),
        (
            Said::Done(
                doing(Verb::Snooze),
                Some("2026-11-30T12:00:00Z".parse().unwrap()),
            ),
            "The nudges of acme\\/wid\\_get#7 are snoozed until 2026-11-30T12:00:00Z.",
        ),
    ] {
        assert_eq!(wording.say(&said), text);
    }
}

#[test]
fn a_button_is_labelled_by_its_verb_a_snooze_naming_its_length() {
    let wording = Wording::default();
    let offered = |verb, snoozes| crate::Offered {
        verb,
        id: crate::OfferId::drawn([7; crate::OFFER_BYTES]),
        snoozes,
    };
    assert_eq!(wording.label(&offered(Verb::Rerun, None)), "Re-run");
    assert_eq!(wording.label(&offered(Verb::Review, None)), "Review");
    assert_eq!(
        wording.label(&offered(
            Verb::Snooze,
            Some(jiff::SignedDuration::from_hours(168))
        )),
        "Snooze a week"
    );
    let worded = Wording::of(Some(&worded(&[(Phrase::SnoozeButton, "Nap {{ lasts }}")])));
    assert_eq!(
        worded.label(&offered(
            Verb::Snooze,
            Some(jiff::SignedDuration::from_hours(2))
        )),
        "Nap 2 hours"
    );
    for (phrase, text) in [
        (Phrase::DoneButton, "Done"),
        (Phrase::ConfirmButton, "Confirm"),
        (Phrase::CancelButton, "Cancel"),
        (Phrase::ConfirmTitle, "Act on the forge?"),
    ] {
        assert_eq!(wording.text(phrase), text);
        let long = worded_long(phrase);
        assert!(Wording::check(&long).is_err(), "{}", phrase.name());
    }
}

fn worded_long(phrase: Phrase) -> BTreeMap<Phrase, String> {
    worded(&[(phrase, &"x".repeat(Phrase::LABEL + 1))])
}

#[test]
fn a_platform_with_no_buttons_names_the_replies_that_press_them() {
    let wording = Wording::default();
    let commands = ["!herald rerun".to_owned(), "!herald snooze 1d".to_owned()];
    assert_eq!(
        wording.act_commands(&commands),
        "To act on it, reply to this post with \\!herald rerun, \\!herald snooze 1d."
    );
    assert_eq!(
        wording.reply_button("Done", "!herald done"),
        "To press Done, reply to this message with \\!herald done."
    );
    let worded = Wording::of(Some(&worded(&[
        (Phrase::ActCommands, "Say {{ commands }}"),
        (Phrase::ReplyButton, "{{ command }} for {{ label }}"),
    ])));
    assert_eq!(worded.act_commands(&commands[..1]), "Say \\!herald rerun");
    assert_eq!(
        worded.reply_button("Con_firm", "!x confirm"),
        "\\!x confirm for Con\\_firm"
    );
}

#[test]
fn a_step_is_told_in_one_line_naming_the_presser_s_login_or_a_maintainer() {
    let wording = Wording::default();
    assert_eq!(
        wording.told(&doing(Verb::Rerun), None, Some("ada")),
        "The job 12 of acme\\/wid\\_get#7 is re-run. Pressed by ada."
    );
    assert_eq!(
        wording.told(&doing(Verb::Rerun), None, None),
        "The job 12 of acme\\/wid\\_get#7 is re-run. Pressed by a maintainer."
    );
}

#[test]
fn an_operator_s_words_are_said_within_herald_s_own_and_herald_s_within_an_operator_s() {
    let doing = Doing {
        verb: Verb::Snooze,
        repository: "o/r".to_owned(),
        number: 1234,
        head: None,
        job: None,
        snoozes: Some(jiff::SignedDuration::from_hours(1)),
    };
    let inner = Wording::of(Some(&worded(&[
        (Phrase::SnoozeWill, "rest for {{ lasts }}"),
        (Phrase::Snoozed, "Resting."),
        (Phrase::Someone, "a colleague"),
    ])));
    assert_eq!(
        inner.acting(&doing, str::to_owned),
        "o/r#1234: herald will rest for an hour."
    );
    assert_eq!(
        inner.told(&doing, None, None),
        "Resting. Pressed by a colleague."
    );
    let outer = Wording::of(Some(&worded(&[(Phrase::Acting, "Next: {{ will }}")])));
    assert_eq!(
        outer.acting(&doing, str::to_owned),
        "Next: snooze its nudges for an hour"
    );
    assert_eq!(outer.text(Phrase::Acting), "Next: {{ will }}");
    assert_eq!(Wording::default().text(Phrase::Acting), "");
}
