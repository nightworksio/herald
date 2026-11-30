use herald_core::{OfferId, Offered, Target, Verb};
use jiff::SignedDuration;

use super::*;

#[test]
fn each_offered_button_is_named_as_the_command_that_presses_it() {
    let offered = |verb, snoozes| Offered {
        verb,
        id: OfferId::of_post(
            (&herald_core::DestinationName::new("d"), "!r:x", "$p"),
            verb,
            snoozes,
        ),
        snoozes,
    };
    let acts = Acts {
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
    };
    assert_eq!(
        commands(&acts, "!h"),
        ["!h rerun", "!h snooze 1d", "!h snooze 1w", "!h dequeue"]
    );
}
