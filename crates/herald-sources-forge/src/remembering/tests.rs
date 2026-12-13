use std::num::NonZeroUsize;

use herald_core::Signal;
use herald_kinds::{Bound, Remembers};

use crate::{Forge, ForgeSource, RunFrom, Runs, SourceOptions};

fn source(forge: Forge, options: SourceOptions) -> ForgeSource {
    ForgeSource {
        forge,
        options: SourceOptions {
            repository: Some("o/r".to_owned()),
            ..options
        },
        names: None,
        fitted: None,
    }
}

fn images(most: Option<usize>) -> SourceOptions {
    SourceOptions {
        signals: Some(vec![Signal::Release, Signal::Package]),
        package_types: Some(vec!["container".to_owned()]),
        most_packages: most.and_then(NonZeroUsize::new),
        ..SourceOptions::default()
    }
}

#[test]
fn a_source_remembers_the_newest_few_beside_every_identity_a_poll_lists_of_tags_and_runs() {
    let plain = source(Forge::GitHub, SourceOptions::default());
    assert_eq!(
        plain.remembering(),
        Remembers {
            identities: 500,
            each: "https://api.github.com".len() + 1 + 20 + 1 + 133,
            key: "remembered",
            bound: Bound::Default,
            per: 1,
            beside: 0,
            besides: &["pages", "page"],
            every: false,
        }
    );
    let listed = SourceOptions {
        repository: Some("o/r".to_owned()),
        signals: Some(vec![Signal::Release, Signal::Tag, Signal::Run]),
        runs: Some(Runs {
            from: Some(vec![RunFrom::Actions, RunFrom::Checks]),
            ..Runs::default()
        }),
        pages: NonZeroUsize::new(16),
        ..SourceOptions::default()
    };
    assert_eq!(listed.reading(Forge::GitHub).listed, 4 * 16 * 30);
    assert_eq!(listed.reading(Forge::GitHub).remembered, 4 * 16 * 30);
    assert_eq!(listed.reading(Forge::GitLab).listed, 5 * 16 * 30);
    let forgetting = SourceOptions {
        remembered: NonZeroUsize::new(4 * 16 * 30 - 1),
        ..listed.clone()
    };
    assert_eq!(
        forgetting.check(Forge::GitHub),
        Err("the cursor remembers 1919 identities, fewer than the 1920 one poll may list of items told by their identity alone, which it would announce again once forgotten; make remembered at least 1920, or remove it".to_owned())
    );
    assert_eq!(
        images(Some(2000)).reading(Forge::GitLab).remembered,
        30 * 4 + 2000
    );
    assert_eq!(images(Some(2000)).reading(Forge::GitHub).remembered, 2000);
    assert_eq!(
        source(Forge::GitLab, images(None)).remembering().besides,
        ["pages", "most_packages", "page"]
    );
    assert_eq!(
        source(Forge::GitLab, images(None)).remembering().each,
        "https://gitlab.com/api/v4".len() + 1 + 255 + 1 + 133
    );
    let mirrored = SourceOptions {
        registry: Some("mirror.example".to_owned()),
        ..images(None)
    };
    assert_eq!(
        source(Forge::GitLab, mirrored).remembering().each,
        "mirror.example".len() + 1 + 255 + 1 + 133
    );
}

#[test]
fn a_store_keeping_small_records_lowers_what_the_source_leaves_unnamed_until_its_cursor_fits() {
    let most = 48_000;
    let unnamed = source(Forge::GitLab, images(None));
    assert!(!unnamed.remembering().fits(most));
    let fitted = unnamed.fitted_to(most).unwrap();
    let remembering = fitted.remembering();
    assert!(remembering.fits(most));
    assert_eq!(remembering.bound, Bound::Fitted);
    assert_eq!(fitted.options.pages, NonZeroUsize::new(1));
    assert_eq!(fitted.fitted, Some(&["pages", "most_packages"][..]));
    let reading = fitted.options.reading(Forge::GitLab);
    assert_eq!(reading.remembered, remembering.fitting(most));
    assert_eq!(reading.listed, reading.remembered);
    assert_eq!(fitted.options.check(Forge::GitLab), Ok(()));
    let roomy = source(Forge::GitHub, SourceOptions::default())
        .fitted_to(most)
        .unwrap();
    assert_eq!(roomy.fitted, Some(&[][..]));
    assert_eq!(
        roomy.options.remembered,
        NonZeroUsize::new(roomy.remembering().fitting(most))
    );
    assert_eq!(
        source(Forge::GitLab, images(Some(1000))).fitted_to(most),
        None
    );
    let named = SourceOptions {
        remembered: NonZeroUsize::new(500),
        ..SourceOptions::default()
    };
    assert_eq!(source(Forge::GitHub, named).fitted_to(1), None);
}
