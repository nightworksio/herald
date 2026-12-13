use std::num::NonZeroUsize;

use herald_core::Signal;
use herald_kinds::{Bound, Remembers, SourceConfig};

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
    assert_eq!(
        SourceConfig::remembers(&unnamed, 0),
        Some(unnamed.remembering())
    );
    let fitted = unnamed.fitted_to(most).unwrap();
    assert_eq!(
        SourceConfig::fitted(&unnamed, most, 0)
            .and_then(|source| source.of::<ForgeSource>().cloned()),
        Some(fitted.clone())
    );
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

fn pulled(most: Option<usize>) -> SourceOptions {
    SourceOptions {
        signals: Some(vec![Signal::Package]),
        packages: vec!["app".to_owned(), "tools".to_owned()],
        package_types: Some(vec!["container".to_owned()]),
        packages_through: Some(crate::PackagesThrough::Registry),
        most_tags: most.and_then(NonZeroUsize::new),
        ..SourceOptions::default()
    }
}

#[test]
fn a_source_reading_images_through_the_registry_remembers_every_tag_of_each_and_is_fitted_by_most_tags()
 {
    let reading = source(Forge::GitHub, pulled(None))
        .options
        .reading(Forge::GitHub);
    assert_eq!(
        (reading.listed, reading.remembered),
        (2 * 10_000, 2 * 10_000)
    );
    let unnamed = source(Forge::GitHub, pulled(None));
    assert_eq!(
        unnamed.remembering().besides,
        ["pages", "most_tags", "page"]
    );
    let most = 1_000_000;
    let fitted = unnamed.fitted_to(most).unwrap();
    assert_eq!(fitted.fitted, Some(&["pages", "most_tags"][..]));
    let fitting = unnamed.remembering().fitting(most);
    assert_eq!(fitted.options.most_tags, NonZeroUsize::new(fitting / 2));
    assert!(fitted.remembering().fits(most));
    assert_eq!(fitted.options.check(Forge::GitHub), Ok(()));
    assert_eq!(
        source(Forge::GitHub, pulled(Some(10_000))).fitted_to(most),
        None
    );
    let tagged = source(
        Forge::GitHub,
        SourceOptions {
            signals: Some(vec![Signal::Tag, Signal::Package]),
            ..pulled(None)
        },
    );
    let fitting = tagged.remembering().fitting(most);
    assert_eq!(
        tagged.fitted_to(most).unwrap().options.most_tags,
        NonZeroUsize::new((fitting - 30) / 2)
    );
    let roomy = source(Forge::GitHub, pulled(Some(100)));
    assert_eq!(roomy.remembering().besides, ["pages", "page"]);
    assert_eq!(roomy.options.reading(Forge::GitHub).remembered, 500);
    assert_eq!(roomy.options.check(Forge::GitHub), Ok(()));
    assert_eq!(
        source(Forge::GitHub, pulled(Some(100_000)))
            .options
            .check(Forge::GitHub),
        Ok(())
    );
    assert_eq!(
        source(Forge::GitHub, pulled(Some(100_001)))
            .options
            .check(Forge::GitHub),
        Err("most_tags is at most 100000; lower it".to_owned())
    );
    let unpulled = SourceOptions {
        packages_through: None,
        token: Some(herald_core::SecretRef {
            secret: "GITHUB_TOKEN".to_owned(),
        }),
        ..pulled(Some(100))
    };
    assert_eq!(
        source(Forge::GitHub, unpulled).options.check(Forge::GitHub),
        Err("most_tags bounds the registry's listing of an image's tags, which packages_through = \"registry\" reads; set packages_through = \"registry\", or remove most_tags".to_owned())
    );
}
