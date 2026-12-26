use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::*;
use crate::bump::proposed;

const NOW: Timestamp = Timestamp::constant(1_793_448_000, 0);

fn rule(written: Value) -> Result<Rule, String> {
    serde_json::from_value::<Rule>(written).map_err(|error| error.to_string())
}

fn moved(package: &str, from: Option<&str>, to: &str) -> Bumped {
    Bumped {
        package: package.to_owned(),
        size: from.and_then(|from| BumpSize::of(from, to)),
    }
}

/// What herald reads of a green minor bump of euclid-ui by Renovate.
fn upgrade() -> Facts {
    Facts {
        author: Some("renovate[bot]".to_owned()),
        bot: Some(true),
        fork: Some(false),
        labels: vec!["dependencies".to_owned()],
        bumps: Some(vec![moved(
            "@conversiemeester/euclid-ui",
            Some("1.2.0"),
            "1.3.0",
        )]),
        paths: Some(vec![
            "package.json".to_owned(),
            "package-lock.json".to_owned(),
        ]),
        green: Some(true),
        approved: Some(false),
        arrived: NOW.checked_sub(SignedDuration::from_hours(2)).ok(),
    }
}

/// euclid SPEC 9.3: green patch and minor upgrades of its packages that
/// touch only the manifest and the lockfile.
fn euclid() -> Rule {
    rule(json!({
        "name": "upgrades",
        "authors": ["renovate*", "dependabot*"],
        "bot": true,
        "bump": ["patch", "minor"],
        "packages": ["@conversiemeester/euclid-*"],
        "checks": "green",
        "paths": ["package.json", "package-lock.json"],
        "after": "1h",
        "not": { "labels": { "any": ["do-not-merge"] } }
    }))
    .unwrap()
}

#[test]
fn euclid_s_rule_takes_a_green_minor_upgrade_of_its_own_packages() {
    let rule = euclid();
    assert_eq!(rule.name, "upgrades");
    assert!(rule.holds(&upgrade(), NOW));
    assert_eq!(
        rule.needs(),
        Needs {
            paths: true,
            checks: true,
            bumps: true,
            approved: false,
            arrived: true,
        }
    );
}

#[test]
fn euclid_s_rule_leaves_a_major_a_red_head_a_stray_path_another_package_or_a_vetoing_label() {
    let rule = euclid();
    let changed: [fn(&mut Facts); 9] = [
        |facts| {
            facts.bumps = Some(vec![moved(
                "@conversiemeester/euclid-ui",
                Some("1.2.0"),
                "2.0.0",
            )]);
        },
        |facts| facts.green = Some(false),
        |facts| facts.paths = Some(vec!["package.json".to_owned(), "src/app.ts".to_owned()]),
        |facts| facts.bumps = Some(vec![moved("left-pad", Some("1.0.0"), "1.0.1")]),
        |facts| facts.labels.push("do-not-merge".to_owned()),
        |facts| facts.author = Some("someone".to_owned()),
        |facts| facts.bot = Some(false),
        |facts| facts.arrived = NOW.checked_sub(SignedDuration::from_mins(10)).ok(),
        |facts| facts.fork = Some(true),
    ];
    for change in changed {
        let mut facts = upgrade();
        change(&mut facts);
        assert!(!rule.holds(&facts, NOW), "{facts:?}");
    }
}

#[test]
fn a_fact_not_read_never_holds_a_rule_whether_it_asks_it_or_its_not_does() {
    let upgrades = euclid();
    let unread: [fn(&mut Facts); 9] = [
        |facts| facts.author = None,
        |facts| facts.bot = None,
        |facts| facts.fork = None,
        |facts| facts.bumps = None,
        |facts| facts.bumps = Some(Vec::new()),
        |facts| facts.bumps = Some(vec![moved("@conversiemeester/euclid-ui", None, "1.3.0")]),
        |facts| facts.paths = None,
        |facts| facts.green = None,
        |facts| facts.arrived = None,
    ];
    for change in unread {
        let mut facts = upgrade();
        change(&mut facts);
        assert!(!upgrades.holds(&facts, NOW), "{facts:?}");
    }
    let approving = rule(json!({
        "name": "approved",
        "labels": { "any": ["dependencies"] },
        "not": { "approved": false }
    }))
    .unwrap();
    assert!(approving.needs().approved);
    let approved = Facts {
        approved: Some(true),
        ..upgrade()
    };
    assert!(approving.holds(&approved, NOW));
    assert!(!approving.holds(&upgrade(), NOW));
    assert!(!approving.holds(
        &Facts {
            approved: None,
            ..upgrade()
        },
        NOW
    ));
}

#[test]
fn a_grouped_bump_is_its_largest_member_s_size_and_every_package_must_match() {
    let rule = euclid();
    let grouped = |bumps| Facts {
        bumps: Some(bumps),
        ..upgrade()
    };
    let ui = |to| moved("@conversiemeester/euclid-ui", Some("1.2.0"), to);
    let core = |to| moved("@conversiemeester/euclid-core", Some("3.0.0"), to);
    assert!(rule.holds(&grouped(vec![ui("1.2.1"), core("3.1.0")]), NOW));
    assert!(!rule.holds(&grouped(vec![ui("1.2.1"), core("4.0.0")]), NOW));
    assert!(!rule.holds(
        &grouped(vec![ui("1.2.1"), moved("left-pad", Some("1.0.0"), "1.0.1")]),
        NOW
    ));
    assert!(!rule.holds(
        &grouped(vec![
            ui("1.2.1"),
            moved("@conversiemeester/euclid-x", None, "1.0.1")
        ]),
        NOW
    ));
}

#[test]
fn a_dependabot_group_is_taken_only_where_its_message_is_read_whole_and_each_step_known() {
    let sized = rule(json!({ "name": "patches", "bump": ["patch"] })).unwrap();
    let named = rule(json!({ "name": "serde", "packages": ["serde"] })).unwrap();
    let barring = rule(json!({
        "name": "barring", "bot": true, "not": { "packages": ["hyper"] }
    }))
    .unwrap();
    let serde = "- dependency-name: serde\n  dependency-version: 1.0.2\n  update-type: version-update:semver-patch\n";
    let read = |updates: usize, entries: &str| Facts {
        bumps: proposed(
            &format!(
                "Bump the weekly group with {updates} updates\n\n---\nupdated-dependencies:\n{serde}{entries}...\n"
            ),
            Some(vec![moved("serde", Some("1.0.1"), "1.0.2")]),
        ),
        ..upgrade()
    };
    let whole = read(1, "");
    for rule in [&sized, &named, &barring] {
        assert!(rule.holds(&whole, NOW), "{}", rule.name);
    }
    let partial = [
        read(2, ""),
        read(1, "- dependency-name: hyper and more\n"),
        read(1, "- dependency-type: indirect\n"),
    ];
    for facts in &partial {
        for rule in [&sized, &named, &barring] {
            assert!(!rule.holds(facts, NOW), "{} {facts:?}", rule.name);
        }
    }
    let unsized_step = read(2, "- dependency-name: serde_json\n");
    assert!(!sized.holds(&unsized_step, NOW));
    assert!(barring.holds(&unsized_step, NOW));
}

#[test]
fn a_fork_s_pull_request_is_taken_only_where_the_rule_says_forks() {
    let forked = Facts {
        fork: Some(true),
        ..upgrade()
    };
    let forking = |forks: Option<bool>| {
        let mut written =
            json!({ "name": "deps", "labels": { "any": ["dependencies"], "none": ["wip"] } });
        if let Some(forks) = forks {
            written["forks"] = json!(forks);
        }
        rule(written).unwrap()
    };
    assert!(!forking(None).holds(&forked, NOW));
    assert!(!forking(Some(false)).holds(&forked, NOW));
    assert!(forking(Some(true)).holds(&forked, NOW));
    let mut wip = upgrade();
    wip.labels.push("wip".to_owned());
    assert!(!forking(Some(true)).holds(&wip, NOW));
    assert_eq!(forking(None).needs(), Needs::default());
}

#[test]
fn a_rule_s_areas_are_read_from_its_source_s_table_and_one_it_lacks_is_refused() {
    let table = BTreeMap::from([
        (
            "deps".to_owned(),
            vec!["package.json".to_owned(), "*.lock".to_owned()],
        ),
        ("web".to_owned(), vec!["web/*".to_owned()]),
    ]);
    let areas = Areas::of(table).unwrap();
    let written = rule(json!({
        "name": "deps",
        "areas": ["deps"],
        "not": { "areas": ["web"] }
    }))
    .unwrap();
    assert_eq!(written.areas(), ["deps", "web"]);
    let zoned = written.clone().zoned(Some(&areas)).unwrap();
    let paths = |paths: &[&str]| Facts {
        paths: Some(paths.iter().map(|path| (*path).to_owned()).collect()),
        ..Facts::default()
    };
    let unforked = |facts: Facts| Facts {
        fork: Some(false),
        ..facts
    };
    assert!(zoned.holds(&unforked(paths(&["package.json", "yarn.lock"])), NOW));
    assert!(!zoned.holds(&unforked(paths(&["package.json", "README.md"])), NOW));
    assert!(!zoned.holds(&unforked(paths(&[])), NOW));
    assert_eq!(
        written.clone().zoned(None),
        Err("the area \"deps\" is named by no table of path globs its source gives; name one of its areas, or give paths".to_owned())
    );
    let other = Areas::of(BTreeMap::from([("deps".to_owned(), vec!["*".to_owned()])])).unwrap();
    assert!(written.zoned(Some(&other)).unwrap_err().contains("\"web\""));
    assert_eq!(euclid().areas(), Vec::<&str>::new());
}

#[test]
fn a_rule_is_named_narrows_by_something_and_its_not_holds_no_not_of_its_own() {
    let refused = |written: Value| rule(written).unwrap_err();
    assert!(refused(json!({ "authors": ["a"] })).contains("a rule is named"));
    assert!(refused(json!({ "name": " a", "authors": ["a"] })).contains("a rule is named"));
    assert!(
        refused(json!({ "name": "a".repeat(MOST_RULE_NAME + 1), "authors": ["a"] }))
            .contains("a rule is named")
    );
    assert!(refused(json!({ "name": "a" })).contains("asks nothing of a pull request"));
    assert!(refused(json!({ "name": "a", "bot": true, "not": {} })).contains("leaves nothing out"));
    for inner in [
        json!({ "name": "b" }),
        json!({ "forks": true }),
        json!({ "not": { "bot": true } }),
    ] {
        assert!(
            refused(json!({ "name": "a", "bot": true, "not": inner }))
                .contains("holds no name, forks or not"),
            "{inner}"
        );
    }
    assert!(refused(json!({ "name": "a", "paths": ["x"], "areas": ["y"] })).contains("not both"));
    let many: Vec<String> = (0..=MOST_RULE_GLOBS).map(|at| format!("p{at}")).collect();
    assert!(refused(json!({ "name": "a", "packages": many })).contains("packages holds 101 globs"));
    assert!(
        refused(json!({ "name": "a", "authors": ["a".repeat(MOST_RULE_GLOB + 1)] }))
            .contains("a glob of authors is longer")
    );
    assert!(refused(json!({ "name": "a", "paths": ["[x"] })).starts_with("paths: "));
    assert!(
        refused(json!({ "name": "a", "bot": true, "not": { "paths": ["x"], "areas": ["y"] } }))
            .contains("not both")
    );
    assert!(refused(json!({ "name": "a", "checks": "red" })).contains("unknown variant"));
}

#[test]
fn a_rule_may_name_as_many_globs_as_are_read_each_as_long_as_is_read() {
    let most: Vec<String> = (0..MOST_RULE_GLOBS).map(|at| format!("p{at}")).collect();
    assert!(rule(json!({ "name": "a", "packages": most })).is_ok());
    let longest = "a".repeat(MOST_RULE_GLOB);
    assert!(rule(json!({ "name": "a", "authors": [longest] })).is_ok());
}

#[test]
fn a_rule_may_be_named_in_as_many_characters_as_are_read() {
    let longest = "a".repeat(MOST_RULE_NAME);
    let named = rule(json!({ "name": longest, "authors": ["a"] })).unwrap();
    assert_eq!(named.name, longest);
}

#[test]
fn a_rule_asking_a_bump_size_or_packages_alone_reads_the_bumps() {
    for written in [
        json!({ "name": "a", "bump": ["patch"] }),
        json!({ "name": "a", "packages": ["left-pad"] }),
    ] {
        assert_eq!(
            rule(written.clone()).unwrap().needs(),
            Needs {
                bumps: true,
                ..Needs::default()
            },
            "{written}"
        );
    }
}

#[test]
fn a_rule_may_hold_until_a_fact_read_fails_it_or_its_not_already_holds() {
    let rule = euclid();
    let listed = Facts {
        bumps: None,
        paths: None,
        green: None,
        arrived: None,
        ..upgrade()
    };
    assert!(rule.may_hold(&listed, NOW));
    assert!(!rule.holds(&listed, NOW));
    let mut vetoed = listed.clone();
    vetoed.labels.push("do-not-merge".to_owned());
    assert!(!rule.may_hold(&vetoed, NOW));
    let human = Facts {
        bot: Some(false),
        ..listed.clone()
    };
    assert!(!rule.may_hold(&human, NOW));
    assert!(!rule.may_hold(
        &Facts {
            fork: None,
            ..listed.clone()
        },
        NOW
    ));
    assert!(!rule.may_hold(
        &Facts {
            fork: Some(true),
            ..listed
        },
        NOW
    ));
}

#[test]
fn a_rule_still_stands_on_a_head_whose_checks_run_again_or_that_arrived_just_now() {
    let rule = euclid();
    let updated = Facts {
        green: None,
        arrived: Some(NOW),
        ..upgrade()
    };
    assert!(!rule.holds(&updated, NOW));
    assert!(rule.stands(&updated, NOW));
    let mut vetoed = updated.clone();
    vetoed.labels.push("do-not-merge".to_owned());
    assert!(!rule.stands(&vetoed, NOW));
    assert!(!rule.stands(
        &Facts {
            paths: None,
            ..updated
        },
        NOW
    ));
}

#[test]
fn needs_read_together_are_every_fact_either_reads() {
    let paths = Needs {
        paths: true,
        ..Needs::default()
    };
    let checks = Needs {
        checks: true,
        approved: true,
        ..Needs::default()
    };
    assert_eq!(
        paths.and(checks),
        Needs {
            paths: true,
            checks: true,
            approved: true,
            ..Needs::default()
        }
    );
}
