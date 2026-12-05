use super::*;

const TAGS: [&str; 7] = [
    "2.8.4",
    "2.8.4-alpine",
    "2.8.4-builder",
    "2.8.4-windowsservercore-ltsc2022",
    "2.8",
    "latest",
    "12.10.3",
];

fn taken(versions: &Versions) -> Vec<&'static str> {
    TAGS.into_iter().filter(|tag| versions.takes(tag)).collect()
}

#[test]
fn a_regex_takes_the_versions_it_matches_whole() {
    let semver = Versions {
        taken: Some(VersionPattern::regex(r"\d+\.\d+\.\d+").unwrap()),
        not: None,
    };
    assert_eq!(taken(&semver), ["2.8.4", "12.10.3"]);
    let anchored = Versions {
        taken: Some(VersionPattern::regex(r"^2\.8.*$").unwrap()),
        not: None,
    };
    assert_eq!(
        taken(&anchored),
        [
            "2.8.4",
            "2.8.4-alpine",
            "2.8.4-builder",
            "2.8.4-windowsservercore-ltsc2022",
            "2.8"
        ]
    );
    let either = Versions {
        taken: Some(VersionPattern::regex("latest|2.8").unwrap()),
        not: None,
    };
    assert_eq!(taken(&either), ["2.8", "latest"]);
}

#[test]
fn not_leaves_out_what_it_matches_whatever_takes_it() {
    let globbed = Versions {
        not: Some(VersionPattern::Glob(Pattern::new("*-*"))),
        ..Versions::glob("*.*.*")
    };
    assert_eq!(taken(&globbed), ["2.8.4", "12.10.3"]);
    let anything_but = Versions {
        taken: None,
        not: Some(VersionPattern::regex("latest|.*-(alpine|builder)").unwrap()),
    };
    assert_eq!(
        taken(&anything_but),
        [
            "2.8.4",
            "2.8.4-windowsservercore-ltsc2022",
            "2.8",
            "12.10.3"
        ]
    );
    assert_eq!(
        taken(&Versions {
            taken: None,
            not: None
        }),
        TAGS
    );
}

#[test]
fn a_regex_herald_cannot_read_or_compile_small_is_refused_with_why() {
    assert!(
        VersionPattern::regex("(1")
            .unwrap_err()
            .starts_with("it is no regular expression herald reads: ")
    );
    assert_eq!(
        VersionPattern::regex(r"\w{1000}\w{1000}\w{1000}").map(drop),
        Err(format!(
            "it compiles to more than {MOST_VERSIONS_COMPILED} bytes"
        ))
    );
}

#[test]
fn two_patterns_are_alike_where_they_are_written_alike() {
    let regex = |text: &str| VersionPattern::regex(text).unwrap();
    assert_eq!(regex("1.*"), regex("1.*"));
    assert_ne!(regex("1.*"), regex("2.*"));
    assert_eq!(
        VersionPattern::Glob(Pattern::new("1.*")),
        VersionPattern::Glob(Pattern::new("1.*"))
    );
    assert_ne!(regex("1.*"), VersionPattern::Glob(Pattern::new("1.*")));
    assert_ne!(VersionPattern::Glob(Pattern::new("1.*")), regex("1.*"));
}
