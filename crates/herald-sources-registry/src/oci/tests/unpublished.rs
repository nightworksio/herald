//! An `oci` source naming one repository the registry has none of yet
//! (ADR-0122).

use std::sync::Arc;

use herald_core::{Cursor, Duration, Identity, Polled};
use herald_kinds::{Poll, Polling, Probed, Unpolled};
use herald_testing::ScriptedHttp;
use jiff::{SignedDuration, Timestamp};

use super::*;
use crate::Unpublished;

const MISSING: &str = r#"{"errors":[{"code":"NAME_UNKNOWN"}]}"#;

fn waiting(window: Option<&str>) -> OciOptions {
    OciOptions {
        unpublished: Some(Unpublished::Wait),
        unpublished_window: window.and_then(Duration::parse),
        ..of("https://registry.example", "acme/app")
    }
}

fn one(options: OciOptions) -> Arc<dyn Poll> {
    let Polling::One(poll) = OciKind::checked(options).unwrap().poller(None, false) else {
        panic!("an oci source naming one repository is polled as one");
    };
    poll
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn polled(
    poll: &Arc<dyn Poll>,
    answers: Vec<Response>,
    cursor: Option<&Cursor>,
    now: Timestamp,
) -> Result<Option<Polled>, Unpolled> {
    pollster::block_on(poll.polled(&ScriptedHttp::new(answers), cursor, now))
}

#[test]
fn a_repository_the_registry_has_none_of_is_waited_for_from_the_poll_that_first_finds_it_missing() {
    let poll = one(waiting(Some("2d")));
    assert_eq!(
        poll.unpublished_window(),
        Some(SignedDuration::from_hours(48))
    );
    let first = at("2026-12-01T00:00:00Z");
    let found = polled(&poll, vec![answer(404, MISSING)], None, first)
        .unwrap()
        .unwrap();
    assert_eq!(found.events, Vec::new());
    assert_eq!(found.unpublished, Some(first));
    let cursor = Cursor {
        unpublished: Some(first),
        ..Cursor::default()
    };
    let later = polled(
        &poll,
        vec![answer(404, MISSING)],
        Some(&cursor),
        at("2026-12-02T00:00:00Z"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(later.unpublished, Some(first));
    assert_eq!(
        polled(
            &poll,
            vec![answer(404, MISSING)],
            Some(&cursor),
            at("2026-12-03T00:00:01Z"),
        )
        .unwrap_err(),
        Unpolled::Answered {
            status: 404,
            reason: format!(
                "registry.example has had no repository acme/app since {first}, past unpublished_window, 2d; check repository, or raise unpublished_window"
            )
        }
    );
}

#[test]
fn a_repository_seen_before_or_not_waited_for_fails_once_the_registry_has_none_of_it() {
    let missing = Unpolled::Answered {
        status: 404,
        reason: "registry.example has no repository acme/app; check repository, or set unpublished = \"wait\" where its first image is still to come".to_owned(),
    };
    let now = at("2026-12-01T00:00:00Z");
    let failing = one(of("https://registry.example", "acme/app"));
    assert_eq!(failing.unpublished_window(), None);
    assert_eq!(
        polled(&failing, vec![answer(404, MISSING)], None, now).unwrap_err(),
        missing
    );
    let seen = Cursor {
        seen: vec![Identity::new("registry.example/acme/app/1.0")],
        ..Cursor::default()
    };
    assert_eq!(
        polled(
            &one(waiting(None)),
            vec![answer(404, MISSING)],
            Some(&seen),
            now
        )
        .unwrap_err(),
        missing
    );
}

#[test]
fn doctor_names_a_repository_still_to_come_as_a_note_and_a_missing_one_as_a_gap() {
    let probed = |options: OciOptions| {
        pollster::block_on(one(options).probed(&ScriptedHttp::new(vec![answer(404, MISSING)])))
    };
    assert_eq!(
        probed(waiting(None)),
        [Probed::note(
            "unpublished",
            "registry.example has no repository acme/app yet; the source waits for its first image up to 30d from the poll that first finds it missing"
        )]
    );
    assert_eq!(
        probed(of("https://registry.example", "acme/app")),
        [Probed::gap(
            "repository",
            "registry.example has no repository acme/app; check repository, or set unpublished = \"wait\" where its first image is still to come"
        )]
    );
}

#[test]
fn unpublished_loads_beside_repository_alone() {
    assert_eq!(waiting(Some("365d")).check(), Ok(()));
    assert_eq!(
        OciOptions {
            repository: None,
            catalog: true,
            ..waiting(None)
        }
        .check(),
        Err((
            "unpublished",
            "unpublished is what a source naming one repository does before it is published, and a catalog lists only pushed repositories; give repository, or remove unpublished".to_owned()
        ))
    );
    assert_eq!(
        OciOptions {
            unpublished: None,
            ..waiting(Some("2d"))
        }
        .check(),
        Err((
            "unpublished_window",
            "unpublished_window is how long a source waits for its repository's first version, which only unpublished = \"wait\" does; set it, or remove unpublished_window".to_owned()
        ))
    );
    assert_eq!(
        waiting(Some("366d")).check(),
        Err((
            "unpublished_window",
            "unpublished_window is at most \"365d\"; shorten it".to_owned()
        ))
    );
}
