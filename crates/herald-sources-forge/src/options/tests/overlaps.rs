//! Overrides as narrow as each other that could name one repository.

use super::*;

#[test]
fn two_overrides_as_narrow_as_each_other_tie_on_signals_and_prerelease_alone() {
    let both = |one: Override, other: Override| {
        SourceOptions {
            repositories: BTreeMap::from([
                ("plugin-*".to_owned(), one),
                ("*-sonarr".to_owned(), other),
            ]),
            ..owner("a")
        }
        .check(Forge::GitHub)
    };
    assert_eq!(
        both(
            signalled(&[Signal::Tag], None),
            signalled(&[Signal::Release], None)
        ),
        Err("repositories \"*-sonarr\" and \"plugin-*\" both set signals, are as narrow as each other and could both name one repository; make one narrower".to_owned())
    );
    let ruled = |prerelease| Override {
        prerelease: Some(prerelease),
        ..Override::default()
    };
    assert_eq!(
        both(ruled(PrereleaseRule::Tag), ruled(PrereleaseRule::Flag)),
        Err("repositories \"*-sonarr\" and \"plugin-*\" both set prerelease, are as narrow as each other and could both name one repository; make one narrower".to_owned())
    );
    assert_eq!(
        both(signalled(&[Signal::Tag], None), ruled(PrereleaseRule::Flag)),
        Ok(())
    );
}

#[test]
fn overrides_whose_classes_share_no_character_do_not_tie() {
    let check = |one: &str, other: &str| {
        SourceOptions {
            repositories: BTreeMap::from([
                (one.to_owned(), signalled(&[Signal::Tag], None)),
                (other.to_owned(), signalled(&[Signal::Release], None)),
            ]),
            ..owner("a")
        }
        .check(Forge::GitHub)
    };
    assert_eq!(check("x[!0-9]", "x[5]"), Ok(()));
    assert_eq!(
        check("x[!0-9]", "x[a]"),
        Err("repositories \"x[!0-9]\" and \"x[a]\" both set signals, are as narrow as each other and could both name one repository; make one narrower".to_owned())
    );
}
