use std::collections::BTreeMap;

use super::*;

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
        assert_ne!(phrase.default_text(), "");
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
        Phrase::Unavailable.default_text()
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
        Phrase::Unavailable.default_text()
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
