use std::collections::BTreeMap;

use herald_core::Validators;

use super::*;

/// The source `gate` announcing `signals` of its repository, with
/// `backfill`, through a route posting each with its title.
fn taking(signals: &str, backfill: usize) -> Config {
    let toml = format!(
        r#"version = 1
[store]
kind = "sqlite"
[destinations.discord]
kind = "discord"
token = {{ secret = "HERALD_DISCORD_TOKEN" }}
[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"
signals = [{signals}]
backfill = {backfill}
[[routes]]
id = "all"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000100"
template = "t"
[templates.t]
title = "{{{{ event.title }}}}"
body = "{{{{ event.body }}}}"
"#
    );
    herald_config::load(
        "herald.toml",
        &toml,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

const ISSUES: &str = "/repos/nightworksio/php-mutation-gate/issues?state=all&sort=updated&direction=desc&per_page=30";

/// The repository's open issues, each by its number and when it was
/// opened, the newest first.
fn opened(issues: &[(u64, &str)]) -> String {
    let listed: Vec<serde_json::Value> = issues
        .iter()
        .map(|(number, at)| {
            serde_json::json!({
                "number": number, "title": format!("Issue {number}"), "state": "open",
                "html_url": format!("https://github.com/nightworksio/php-mutation-gate/issues/{number}"),
                "user": { "login": "ann", "type": "User" },
                "created_at": at, "updated_at": at, "closed_at": null,
            })
        })
        .collect();
    serde_json::Value::Array(listed).to_string()
}

/// What a poll of `config` swept, its release listing answered with
/// `v1` alone, its issue listing with `issues`, and the first `posts`
/// posts it sends.
fn polled(config: &Config, store: &Failing, issues: &str, posts: usize) -> Sweep {
    polled_since(config, store, (issues, None), posts)
}

/// The same, its issue listing asked for the issues changed since a mark
/// where one is given.
fn polled_since(
    config: &Config,
    store: &Failing,
    (issues, since): (&str, Option<&str>),
    posts: usize,
) -> Sweep {
    let released = releases(&["v1"]);
    let listed = since.map_or_else(
        || ISSUES.to_owned(),
        |since| format!("{ISSUES}&since={since}"),
    );
    let mut answers = vec![(RELEASES, 200, released.as_str())];
    if !issues.is_empty() {
        answers.push((listed.as_str(), 200, issues));
    }
    answers.push(REPOSITORY);
    answers.extend(std::iter::repeat_n(POSTED, posts));
    swept(config, store, &Script::answering(&answers))
}

fn identities(sweep: &Sweep) -> Vec<String> {
    let Sweep::Polled { announced, .. } = sweep else {
        panic!("the source was not polled: {sweep:?}");
    };
    announced
        .iter()
        .map(|fresh| fresh.event.identity().as_str().to_owned())
        .collect()
}

fn begun(sweep: &Sweep) -> BTreeSet<Signal> {
    let Sweep::Polled { begun, .. } = sweep else {
        panic!("the source was not polled: {sweep:?}");
    };
    begun.clone()
}

/// A store holding `gate`'s cursor `cursor`, written as one written
/// before a cursor kept the signals its poll asked.
fn kept(cursor: &Cursor) -> Failing {
    let store = healthy();
    pollster::block_on(
        store
            .inner
            .put_cursor(&SourceName::new("gate"), cursor, None),
    )
    .unwrap();
    store
}

#[test]
fn a_signal_a_source_takes_later_is_first_polled_as_a_new_source_is() {
    let store = healthy();
    let first = polled(&taking(r#""release""#, 0), &store, "", 0);
    assert!(matches!(first, Sweep::Polled { first: true, .. }));
    assert_eq!(
        cursor(&store).unwrap().polled,
        BTreeSet::from([Signal::Release])
    );
    let both = taking(r#""release", "issue""#, 0);
    let older = opened(&[(4, "2026-11-18T08:00:00Z")]);
    let taken = polled(&both, &store, &older, 0);
    assert_eq!(identities(&taken), Vec::<String>::new());
    assert_eq!(begun(&taken), BTreeSet::from([Signal::Issue]));
    assert!(matches!(taken, Sweep::Polled { first: false, .. }));
    assert_eq!(
        cursor(&store).unwrap().polled,
        BTreeSet::from([Signal::Release, Signal::Issue])
    );
    let newer = opened(&[(5, "2026-11-19T08:00:00Z"), (4, "2026-11-18T08:00:00Z")]);
    let later = polled_since(&both, &store, (&newer, Some("2026-11-18T08:00:00Z")), 1);
    assert_eq!(identities(&later), ["github.com/1/issue/5/opened"]);
    assert_eq!(begun(&later), BTreeSet::new());
}

#[test]
fn the_first_poll_of_a_signal_taken_later_announces_its_newest_backfill() {
    let store = healthy();
    let first = polled(&taking(r#""release""#, 1), &store, "", 1);
    assert_eq!(identities(&first), ["github.com/1/v1"]);
    let issues = opened(&[(5, "2026-11-19T08:00:00Z"), (4, "2026-11-18T08:00:00Z")]);
    let taken = polled(&taking(r#""release", "issue""#, 1), &store, &issues, 1);
    assert_eq!(identities(&taken), ["github.com/1/issue/5/opened"]);
    assert_eq!(begun(&taken), BTreeSet::from([Signal::Issue]));
}

#[test]
fn a_cursor_naming_no_signal_begins_only_one_it_keeps_nothing_of() {
    let seen = Cursor {
        seen: super::seen(&["v1"]),
        ..Cursor::default()
    };
    let both = taking(r#""release", "issue""#, 0);
    let issues = opened(&[(4, "2026-11-18T08:00:00Z")]);
    let store = kept(&seen);
    let unkept = polled(&both, &store, &issues, 0);
    assert_eq!(identities(&unkept), Vec::<String>::new());
    assert_eq!(begun(&unkept), BTreeSet::from([Signal::Issue]));
    let listed = Cursor {
        listings: BTreeMap::from([("issue".to_owned(), Validators::default())]),
        ..seen
    };
    let store = kept(&listed);
    let polled_before = polled(&both, &store, &issues, 1);
    assert_eq!(identities(&polled_before), ["github.com/1/issue/4/opened"]);
    assert_eq!(begun(&polled_before), BTreeSet::new());
}
