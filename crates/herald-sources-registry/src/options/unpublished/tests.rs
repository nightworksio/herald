use herald_core::Duration;

use super::*;
use crate::Registry;

fn waiting(window: Option<&str>) -> RegistryOptions {
    RegistryOptions {
        package: Some("sdk-ts".to_owned()),
        unpublished: Some(Unpublished::Wait),
        unpublished_window: window.and_then(Duration::parse),
        ..RegistryOptions::default()
    }
}

#[test]
fn a_source_naming_one_package_may_wait_for_its_first_version_within_a_window() {
    assert_eq!(waiting(None).check(Registry::Npm), Ok(()));
    assert_eq!(waiting(None).waits(), Some(UNPUBLISHED_WINDOW));
    assert_eq!(
        waiting(Some("2d")).waits(),
        Some(SignedDuration::from_hours(48))
    );
    assert_eq!(waiting(Some("365d")).check(Registry::Npm), Ok(()));
    assert_eq!(
        waiting(Some("366d")).check(Registry::Npm),
        Err("unpublished_window is at most \"365d\"; shorten it".to_owned())
    );
    let failing = RegistryOptions {
        unpublished: Some(Unpublished::Fail),
        ..waiting(None)
    };
    assert_eq!(failing.check(Registry::Npm), Ok(()));
    assert_eq!(failing.waits(), None);
    assert_eq!(RegistryOptions::default().waits(), None);
}

#[test]
fn a_poll_still_waits_when_the_window_has_just_passed_and_stops_waiting_after_it() {
    let since: Timestamp = "2026-11-01T00:00:00Z".parse().unwrap();
    let window = SignedDuration::from_hours(48);
    let cursor = Cursor {
        unpublished: Some(since),
        ..Cursor::default()
    };
    assert_eq!(
        super::waiting(window, Some(&cursor), since + window),
        Ok(Polled {
            unpublished: Some(since),
            ..Polled::default()
        })
    );
    assert_eq!(
        super::waiting(
            window,
            Some(&cursor),
            since + window + SignedDuration::from_secs(1)
        ),
        Err(since)
    );
}

#[test]
fn unpublished_and_its_window_are_refused_where_they_mean_nothing() {
    let windowed = RegistryOptions {
        unpublished: None,
        ..waiting(Some("2d"))
    };
    assert_eq!(
        windowed.check(Registry::CratesIo),
        Err("unpublished_window is how long a source waits for its package's first version, which only unpublished = \"wait\" does; set it, or remove unpublished_window".to_owned())
    );
    let scoped = RegistryOptions {
        package: None,
        scope: Some("@acme".to_owned()),
        ..waiting(None)
    };
    assert_eq!(
        scoped.check(Registry::Npm),
        Err("unpublished is what a source naming one package does before it is published, and a namespace lists only published packages; give package, or remove unpublished".to_owned())
    );
}
