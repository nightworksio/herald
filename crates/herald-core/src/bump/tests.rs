use lunarlight_version::PatternError;

use super::*;

fn shipped() -> Vec<BumpPattern> {
    Bumper::ALL
        .iter()
        .flat_map(|bumper| bumper.patterns())
        .map(|text| BumpPattern::new(text).unwrap())
        .collect()
}

#[allow(clippy::unnecessary_wraps)]
fn bump(package: &str, to: Option<&str>) -> Option<Bump> {
    Some(Bump {
        package: package.to_owned(),
        to: to.map(str::to_owned),
    })
}

#[test]
fn the_shipped_patterns_read_dependabot_and_renovate_titles() {
    let patterns = shipped();
    let read = |title: &str| bumped(&patterns, title);
    assert_eq!(
        read("Bump serde from 1.0.1 to 1.0.2"),
        bump("serde", Some("1.0.2"))
    );
    assert_eq!(
        read("build(deps): Bump crate-ci/typos from 1.52.1 to 1.52.2 in the actions group"),
        bump("crate-ci/typos", Some("1.52.2"))
    );
    assert_eq!(
        read("chore(deps): update dependency left-pad to v2.0.1"),
        bump("left-pad", Some("2.0.1"))
    );
    assert_eq!(
        read("Update Rust crate jiff to 0.3"),
        bump("Rust crate jiff", Some("0.3"))
    );
    assert_eq!(
        read("Update actions/checkout action to v5 (major)"),
        bump("actions/checkout action", Some("5"))
    );
    assert_eq!(read("Bump the actions group with 2 updates"), None);
    assert_eq!(read("Add a queue"), None);
}

#[test]
fn a_leading_v_is_dropped_only_before_a_digit() {
    let pattern = BumpPattern::new("{package} {to}").unwrap();
    for (title, to) in [
        ("a v2.0", "2.0"),
        ("a V2", "2"),
        ("a 2.0", "2.0"),
        ("a vnext", "vnext"),
        ("a v", "v"),
    ] {
        assert_eq!(pattern.read(title), bump("a", Some(to)), "{title}");
    }
}

#[test]
fn a_pattern_without_to_reads_the_package_alone() {
    let pattern = BumpPattern::new("deps: refresh {package}").unwrap();
    assert_eq!(pattern.as_str(), "deps: refresh {package}");
    assert_eq!(
        pattern.read("DEPS: Refresh lockfile"),
        bump("lockfile", None)
    );
    assert_eq!(pattern.read("deps: refresh "), None);
    assert_eq!(pattern.read("deps: refres"), None);
}

#[test]
fn to_takes_the_whole_run_up_to_whitespace() {
    let pattern = BumpPattern::new("{package} -> {to}").unwrap();
    assert_eq!(pattern.read("a -> 1.2.3"), bump("a", Some("1.2.3")));
    assert_eq!(pattern.read("a -> 1.2.3 now"), None);
    assert_eq!(pattern.read("a -> "), None);
    let trailing = BumpPattern::new("{package} -> {to} *").unwrap();
    assert_eq!(trailing.read("a -> 1.2 now"), bump("a", Some("1.2")));
}

#[test]
fn the_package_is_the_shortest_run_that_lets_the_rest_match() {
    let pattern = BumpPattern::new("{package} to {to}").unwrap();
    assert_eq!(pattern.read("a to b to 3"), bump("a to b", Some("3")));
    let spaced = BumpPattern::new("{package} to {to}*").unwrap();
    assert_eq!(spaced.read("a to b to 3"), bump("a", Some("b")));
    assert_eq!(spaced.read(" to 3"), None);
}

#[test]
fn a_title_is_read_up_to_its_longest() {
    let pattern = BumpPattern::new("{package}").unwrap();
    let long = "x".repeat(LONGEST_TITLE + 10);
    assert_eq!(pattern.read(&long), bump(&"x".repeat(LONGEST_TITLE), None));
}

#[test]
fn a_pattern_names_its_package_once_and_no_other_placeholder() {
    assert_eq!(BumpPattern::new("Bump {to}"), Err(PatternError::NoPackage));
    assert_eq!(
        BumpPattern::new("{package} {package}"),
        Err(PatternError::Repeated {
            placeholder: "package"
        })
    );
    assert_eq!(
        BumpPattern::new("{package} {to} {to}"),
        Err(PatternError::Repeated { placeholder: "to" })
    );
    assert_eq!(
        BumpPattern::new("{package} {from} {from}"),
        Err(PatternError::Repeated {
            placeholder: "from"
        })
    );
    assert_eq!(
        BumpPattern::new("{package} {by}"),
        Err(PatternError::Unknown {
            placeholder: "by".to_owned()
        })
    );
    assert_eq!(
        BumpPattern::new("{package} {to"),
        Err(PatternError::Unclosed),
    );
    assert_eq!(
        PatternError::NoPackage.to_string(),
        "a bump pattern names the package as {package}"
    );
    assert_eq!(
        PatternError::Repeated { placeholder: "to" }.to_string(),
        "a bump pattern names {to} once"
    );
    assert_eq!(
        PatternError::Unclosed.to_string(),
        "a bump pattern closes each {placeholder}"
    );
    assert_eq!(
        PatternError::Unknown {
            placeholder: "by".to_owned()
        }
        .to_string(),
        "a bump pattern names {package}, {from} and {to}, not {by}"
    );
    assert_eq!(
        BumpPattern::new(&format!("{{package}}{}", "*".repeat(1024))),
        Err(PatternError::TooLong { limit: 1024 })
    );
}

#[test]
fn many_wildcards_against_a_long_title_still_answer() {
    let pattern = BumpPattern::new("*a*a*a*a*{package}*b").unwrap();
    let title = "a".repeat(LONGEST_TITLE);
    assert_eq!(pattern.read(&title), None);
}

#[test]
fn the_first_pattern_that_reads_a_title_names_its_bump() {
    let patterns = vec![
        BumpPattern::new("Bump {package} from * to {to}").unwrap(),
        BumpPattern::new("Bump {package}*").unwrap(),
    ];
    assert_eq!(
        bumped(&patterns, "Bump a from 1 to 2"),
        bump("a", Some("2"))
    );
    assert_eq!(bumped(&patterns, "Bump b"), bump("b", None));
    assert_eq!(bumped(&[], "Bump b"), None);
}

#[test]
fn every_shipped_reader_is_named_and_every_pattern_of_it_is_one() {
    let names: Vec<&str> = Bumper::ALL.iter().map(|bumper| bumper.name()).collect();
    assert_eq!(names, ["dependabot", "renovate"]);
    assert_eq!(SHIPPED.len(), shipped().len());
    assert_eq!(SHIPPED.len(), 3);
}

#[test]
fn a_config_s_own_patterns_read_before_the_shipped_readers() {
    let own = vec![BumpPattern::new("Bump {package} *").unwrap()];
    let title = "Bump serde from 1 to 2";
    assert_eq!(read_bump(&own, title), bump("serde", None));
    assert_eq!(read_bump(&[], title), bump("serde", Some("2")));
    assert_eq!(read_bump(&[], "Fix a typo"), None);
}

#[test]
fn a_bump_s_size_is_the_first_part_of_its_version_that_changes() {
    let size = |from: &str, to: &str| BumpSize::of(from, to);
    assert_eq!(size("1.0.1", "1.0.2"), Some(BumpSize::Patch));
    assert_eq!(size("1.0.1", "1.1.0"), Some(BumpSize::Minor));
    assert_eq!(size("1.9", "2"), Some(BumpSize::Major));
    assert_eq!(size("0.3", "0.3.1"), Some(BumpSize::Patch));
    assert_eq!(size("1.2.3", "1.2.3"), None);
    assert_eq!(size("1.2.3-beta", "1.2.3"), None);
    assert_eq!(size("1..2", "1.2"), None);
    assert_eq!(size("1.2.3.4", "1.2.3.5"), None);
    assert_eq!(size("^1.2", "1.3"), None);
    assert_eq!(
        [BumpSize::Patch, BumpSize::Minor, BumpSize::Major].map(BumpSize::name),
        ["patch", "minor", "major"]
    );
    assert!(BumpSize::Patch < BumpSize::Minor && BumpSize::Minor < BumpSize::Major);
}

#[test]
fn a_title_naming_where_a_bump_goes_from_gives_its_size() {
    let read = |title: &str| read_moved(&[], title);
    let moved = read("Bump serde from v1.0.1 to 1.1.0").unwrap();
    assert_eq!(moved.bump, bump("serde", Some("1.1.0")).unwrap());
    assert_eq!(moved.from.as_deref(), Some("1.0.1"));
    assert_eq!(moved.size(), Some(BumpSize::Minor));
    let renovate = read("chore(deps): update dependency left-pad to v2.0.1").unwrap();
    assert_eq!((renovate.size(), renovate.from), (None, None));
    let own = [BumpPattern::new("deps: {package} {from} -> {to}").unwrap()];
    let moved = read_moved(&own, "deps: a 1.0 -> 1.0.1").unwrap();
    assert_eq!(moved.size(), Some(BumpSize::Patch));
    let unread = BumpPattern::new("deps: {package} {from}").unwrap();
    assert_eq!(unread.moved("deps: a 1.0").unwrap().size(), None);
    assert_eq!(read("Add a queue"), None);
}

/// A package bumped, and how far.
fn sizing(package: &str, size: Option<BumpSize>) -> Bumped {
    Bumped {
        package: package.to_owned(),
        size,
    }
}

/// A message of Dependabot's that opens with `subject`, says `text`, and
/// lists `entries` in its metadata.
fn dependabot(subject: &str, text: &str, entries: &str) -> String {
    format!(
        "{subject}\n\n{text}\n\n---\nupdated-dependencies:\n{entries}...\n\nSigned-off-by: dependabot[bot] <support@github.com>\n"
    )
}

/// The metadata's entry for `package` at `version`, moved by `kind`.
fn entry(package: &str, version: &str, kind: &str) -> String {
    format!(
        "- dependency-name: {package}\n  dependency-version: {version}\n  dependency-type: direct:production\n  update-type: version-update:semver-{kind}\n  dependency-group: weekly\n"
    )
}

#[test]
fn dependabot_s_commit_metadata_names_each_package_and_its_size() {
    let entries = [
        entry("\"@conversiemeester/euclid-ui\"", "1.3.0", "minor"),
        entry("left-pad", "1.0.1", "patch"),
        entry("hyper", "2.0.0", "major"),
        entry("odd", "2.0.0", "other"),
        "- dependency-name: bare\n".to_owned(),
    ]
    .concat();
    let message = dependabot(
        "Bump the npm group with 5 updates",
        "Bumps the npm group with 5 updates.",
        &entries,
    );
    assert_eq!(
        proposed(&message, Some(vec![sizing("titled", None)])),
        Some(vec![
            sizing("@conversiemeester/euclid-ui", Some(BumpSize::Minor)),
            sizing("left-pad", Some(BumpSize::Patch)),
            sizing("hyper", Some(BumpSize::Major)),
            sizing("odd", None),
            sizing("bare", None),
        ])
    );
}

#[test]
fn a_message_without_dependabot_s_metadata_leaves_the_bumps_to_the_title() {
    let titled = Some(vec![sizing("Rust crate jiff", None)]);
    for message in [
        "Update Rust crate jiff to 0.3",
        "Bump serde from 1.0.1 to 1.0.2",
        "tidy",
        "",
    ] {
        assert_eq!(proposed(message, titled.clone()), titled, "{message}");
    }
    assert_eq!(proposed("tidy", None), None);
}

#[test]
fn a_message_not_read_whole_names_no_bump_whatever_the_title_does() {
    let patch = entry("serde", "1.0.2", "patch");
    let group = "Bump the weekly group with 1 update";
    let most = entry("serde", "1.0.2", "patch").repeat(lunarlight_version::MOST_UPDATES);
    let unread = [
        dependabot("Bump the weekly group with 2 updates", "", &patch),
        dependabot(
            group,
            "",
            &format!("{patch}{}", entry("a, b", "2.0.0", "major")),
        ),
        dependabot(
            group,
            "",
            &format!("{patch}{}", entry("a b", "2.0.0", "major")),
        ),
        dependabot(group, "", &format!("{patch}- dependency-type: indirect\n")),
        dependabot(
            group,
            "",
            &format!("{most}{}", entry("hyper", "2.0.0", "major")),
        ),
        dependabot(
            group,
            &"x".repeat(lunarlight_version::MOST_MESSAGE_BYTES),
            &patch,
        ),
        dependabot("Tidy the lockfile", "", &patch),
        dependabot(group, "", ""),
        "updated-dependencies:\n- dependency-name: serde\n".to_owned(),
    ];
    for message in unread {
        let titled = Some(vec![sizing("serde", Some(BumpSize::Patch))]);
        let start: String = message.chars().take(400).collect();
        assert_eq!(proposed(&message, titled), None, "{start}");
    }
}

/// Three of Dependabot's messages for a group of one update, as herald's
/// own history holds them, each with the package it moves and how far.
const ONE_UPDATE: [(&str, &str, BumpSize); 3] = [
    (
        "build(deps): Bump actions/setup-node\n\nBumps the actions group with 1 update: [actions/setup-node](https://github.com/actions/setup-node).\n\n\nUpdates `actions/setup-node` from 7.1.0 to 7.2.0\n- [Release notes](https://github.com/actions/setup-node/releases)\n\n---\nupdated-dependencies:\n- dependency-name: actions/setup-node\n  dependency-version: 7.2.0\n  dependency-type: direct:production\n  update-type: version-update:semver-minor\n  dependency-group: actions\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>",
        "actions/setup-node",
        BumpSize::Minor,
    ),
    (
        "build(deps): Bump crate-ci/typos\n\nBumps the actions group with 1 update: [crate-ci/typos](https://github.com/crate-ci/typos).\n\n\nUpdates `crate-ci/typos` from 1.52.2 to 1.53.0\n- [Release notes](https://github.com/crate-ci/typos/releases)\n- [Changelog](https://github.com/crate-ci/typos/blob/main/CHANGELOG.md)\n\n---\nupdated-dependencies:\n- dependency-name: crate-ci/typos\n  dependency-version: 1.53.0\n  dependency-type: direct:production\n  update-type: version-update:semver-minor\n  dependency-group: actions\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>",
        "crate-ci/typos",
        BumpSize::Minor,
    ),
    (
        "build(deps-dev): Bump wrangler in /deploy/tools in the npm group\n\nBumps the npm group in /deploy/tools with 1 update: [wrangler](https://github.com/cloudflare/workers-sdk/tree/HEAD/packages/wrangler).\n\n\nUpdates `wrangler` from 4.169.0 to 4.169.1\n- [Release notes](https://github.com/cloudflare/workers-sdk/releases)\n\n---\nupdated-dependencies:\n- dependency-name: wrangler\n  dependency-version: 4.169.1\n  dependency-type: direct:development\n  update-type: version-update:semver-patch\n  dependency-group: npm\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>",
        "wrangler",
        BumpSize::Patch,
    ),
];

#[test]
fn a_group_of_one_update_is_read_whole_though_its_subject_names_no_version() {
    for (message, package, step) in ONE_UPDATE {
        assert_eq!(
            proposed(message, None),
            Some(vec![sizing(package, Some(step))]),
            "{package}"
        );
    }
}

#[test]
fn a_subject_that_names_one_package_is_refused_where_anything_else_disagrees() {
    let subject = "Bump serde";
    let text = "Updates `serde` from 1.0.1 to 1.0.2";
    let patch = entry("serde", "1.0.2", "patch");
    let hyper = entry("hyper", "2.0.0", "major");
    let titled = Some(vec![sizing("serde", Some(BumpSize::Patch))]);
    for (what, message) in [
        ("the metadata alone", dependabot(subject, "", &patch)),
        (
            "metadata of another package",
            dependabot(subject, text, &hyper),
        ),
        (
            "a second package in the metadata",
            dependabot(subject, text, &format!("{patch}{hyper}")),
        ),
        (
            "a second package in the text",
            dependabot(
                subject,
                &format!("{text}\nUpdates `hyper` from 1.0.0 to 2.0.0"),
                &patch,
            ),
        ),
        (
            "a sentence of another package that is not read",
            dependabot(subject, &format!("{text}\nUpdates `hyper` to"), &patch),
        ),
        (
            "a body that declares a second update",
            dependabot(
                subject,
                &format!("Bumps the npm group with 2 updates.\n\n{text}"),
                &patch,
            ),
        ),
    ] {
        assert_eq!(proposed(&message, titled.clone()), None, "{what}");
    }
    assert_eq!(
        proposed(&dependabot(subject, text, &patch), None),
        titled,
        "the text and the metadata agree"
    );
}

#[test]
fn a_package_moves_by_the_larger_of_what_its_metadata_and_its_versions_say() {
    let said = |from: &str, to: &str, entry: &str| {
        proposed(
            &dependabot(
                "Bump the weekly group with 1 update",
                &format!("Updates `serde` from {from} to {to}"),
                entry,
            ),
            None,
        )
    };
    let unversioned = |step: &str| {
        format!("- dependency-name: serde\n  update-type: version-update:semver-{step}\n")
    };
    let patch = entry("serde", "2.0.0", "patch");
    let cases = [
        ("1.0.0", "2.0.0", patch.clone(), Some(BumpSize::Major)),
        (
            "1.9.9",
            "2.0.0",
            entry("serde", "2.0.0", "major"),
            Some(BumpSize::Major),
        ),
        ("2.0.0", "2.0.0", patch.clone(), Some(BumpSize::Patch)),
        ("2.0.0-rc.1", "2.0.0", patch, Some(BumpSize::Patch)),
        ("1.0.1", "1.0.2", entry("serde", "2.0.0", "patch"), None),
        ("1.0.1", "1.0.2", entry("serde", "1.0.2", "other"), None),
        (
            "1.0.1",
            "1.0.2",
            "- dependency-name: serde\n  dependency-version: 1.0.2\n".to_owned(),
            None,
        ),
        (
            "1.0.1",
            "1.0.2",
            unversioned("minor"),
            Some(BumpSize::Minor),
        ),
        ("1.0.1", "1.0.2", unversioned("other"), None),
    ];
    for (from, to, entry, size) in cases {
        assert_eq!(
            said(from, to, &entry),
            Some(vec![sizing("serde", size)]),
            "{from} {to} {entry}"
        );
    }
    let twice = dependabot(
        "Bump the weekly group across 2 directories with 1 update",
        "Updates `serde` from 1.0.1 to 1.0.2\nUpdates `serde` from 1.0.0 to 2.0.0",
        &entry("serde", "1.0.2", "patch"),
    );
    assert_eq!(
        proposed(&twice, None),
        Some(vec![
            sizing("serde", Some(BumpSize::Patch)),
            sizing("serde", Some(BumpSize::Major)),
        ])
    );
}

#[test]
fn a_title_s_bump_is_sized_by_its_versions() {
    let moved = read_moved(&[], "Bump serde from 1.0.1 to 1.0.2").unwrap();
    assert_eq!(Bumped::from(&moved), sizing("serde", Some(BumpSize::Patch)));
}
