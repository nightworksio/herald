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

#[test]
fn dependabot_s_commit_metadata_names_each_package_and_its_size() {
    let message = "Bump the npm group with 2 updates\n\nBumps ...\n\n---\nupdated-dependencies:\n- dependency-name: \"@conversiemeester/euclid-ui\"\n  dependency-type: direct:production\n  update-type: version-update:semver-minor\n- dependency-name: left-pad\n  dependency-type: direct:development\n  update-type: version-update:semver-patch\n- dependency-name: odd\n  update-type: version-update:semver-other\n- dependency-name: bare\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>\n";
    let bumped = |package: &str, size| Bumped {
        package: package.to_owned(),
        size,
    };
    assert_eq!(
        dependabot(message),
        Some(vec![
            bumped("\"@conversiemeester/euclid-ui\"", Some(BumpSize::Minor)),
            bumped("left-pad", Some(BumpSize::Patch)),
            bumped("odd", None),
            bumped("bare", None),
        ])
    );
    assert_eq!(dependabot("Bump serde from 1.0.1 to 1.0.2"), None);
    assert_eq!(dependabot("updated-dependencies:\n---\n"), None);
    assert_eq!(
        dependabot(
            "updated-dependencies:\n  update-type: version-update:semver-major\n- dependency-name: a\n  update-type: version-update:semver-major"
        ),
        Some(vec![bumped("a", Some(BumpSize::Major))])
    );
    let moved = read_moved(&[], "Bump serde from 1.0.1 to 1.0.2").unwrap();
    assert_eq!(Bumped::from(&moved), bumped("serde", Some(BumpSize::Patch)));
}

#[test]
fn dependabot_s_commit_metadata_ends_where_its_yaml_document_ends() {
    for end in ["...", "---"] {
        let message =
            format!("updated-dependencies:\n- dependency-name: a\n{end}\n- dependency-name: b\n");
        assert_eq!(
            dependabot(&message),
            Some(vec![Bumped {
                package: "a".to_owned(),
                size: None,
            }]),
            "{end}"
        );
    }
}
