use herald_core::{Entry, OfferId, Offered, Step, Target, Verb, convert};
use jiff::SignedDuration;

use super::{Acts, Announcement, Matrix, Value, commands};

fn content(matrix: &Matrix, announcement: &Announcement) -> Value {
    let entry = Entry::new(announcement.key);
    let request = matrix.request(&Step::Post, announcement, &entry).unwrap();
    serde_json::from_slice(&request.body).unwrap()
}

#[test]
fn each_offered_button_is_named_as_the_command_that_presses_it() {
    let acts = acts();
    assert_eq!(
        commands(&acts, "!h"),
        ["!h rerun", "!h snooze 1d", "!h snooze 1w", "!h dequeue"]
    );
}

#[test]
fn a_post_of_a_destination_taking_commands_names_those_that_press_its_buttons() {
    let mut announcement = herald_testing::sample::announcement();
    announcement.acts = Some(acts());
    let matrix = || {
        Matrix::new(
            "https://matrix.example",
            lunarlight_secret::Secret::named("HERALD_MATRIX_TOKEN", "t0ken"),
            crate::options::RouteOptions {
                room: "!r:x".to_owned(),
            },
        )
    };
    let commanded = matrix().commanding("!h", herald_core::Wording::default());
    let shown = content(&commanded, &announcement);
    let told =
        "To act on it, reply to this post with !h rerun, !h snooze 1d, !h snooze 1w, !h dequeue.";
    assert!(shown["body"].as_str().unwrap().ends_with(told), "{shown}");
    assert!(
        shown["formatted_body"]
            .as_str()
            .unwrap()
            .contains("!h dequeue"),
        "{shown}"
    );
    let silent = content(&matrix(), &announcement);
    assert!(
        !silent["body"].as_str().unwrap().contains("To act"),
        "{silent}"
    );
}

#[test]
fn a_matrix_to_pill_in_told_text_is_its_text_alone_never_a_link() {
    let pill = "[pill](https://matrix.to/#/@a:b)";
    assert_eq!(
        convert(pill, crate::matrix::MARKUP).html(),
        Some("<p>pill</p>")
    );
    assert_ne!(
        convert(pill, herald_core::Markup::HTML).html(),
        Some("<p>pill</p>")
    );
}

fn acts() -> Acts {
    let offered = |verb, snoozes| Offered {
        verb,
        id: OfferId::of_post(
            (&herald_core::DestinationName::new("d"), "!r:x", "$p"),
            verb,
            snoozes,
        ),
        snoozes,
    };
    Acts {
        target: Target {
            host: "github.com".to_owned(),
            repository: "o/r".to_owned(),
            number: 1,
            head: None,
            page: "https://github.com/o/r/pull/1/files".to_owned(),
            source: None,
            rule: None,
            job: None,
        },
        offered: vec![
            offered(Verb::Rerun, None),
            offered(Verb::Snooze, Some(SignedDuration::from_hours(24))),
            offered(Verb::Snooze, Some(SignedDuration::from_hours(168))),
            offered(Verb::Dequeue, None),
        ],
        lasts: SignedDuration::from_hours(24),
        confirm: herald_core::Confirm::SignIn,
    }
}
