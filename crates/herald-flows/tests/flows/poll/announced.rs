use std::collections::{BTreeMap, BTreeSet};

use herald_core::{Cursor, Identity, Signal, SourceName};
use herald_ports::Cursors;
use jiff::{SignedDuration, Timestamp};

use super::*;

const DAY: SignedDuration = SignedDuration::from_hours(24);

fn ago(days: i32) -> Timestamp {
    NOON.checked_sub(DAY * days).unwrap()
}

/// GitHub's releases `versions`, each published as many days before noon
/// as it says.
fn dated(versions: &[(&str, i32)]) -> String {
    let releases: Vec<serde_json::Value> = versions
        .iter()
        .map(|(version, days)| {
            serde_json::json!({
                "tag_name": version,
                "name": format!("php-mutation-gate {version}"),
                "body": "## Added",
                "draft": false,
                "prerelease": false,
                "published_at": ago(*days).to_string(),
                "html_url": format!("https://github.com/nightworksio/php-mutation-gate/releases/tag/{version}"),
            })
        })
        .collect();
    serde_json::Value::Array(releases).to_string()
}

/// A cursor that told Releases by their time from `began`, having seen
/// `versions`.
fn begun(store: &Failing, began: Timestamp, versions: &[&str]) {
    let cursor = Cursor {
        seen: seen(versions),
        project: Some("php-mutation-gate".to_owned()),
        polled: BTreeSet::from([Signal::Release]),
        signals_began: BTreeMap::from([(Signal::Release, began)]),
        ..Cursor::default()
    };
    pollster::block_on(
        store
            .inner
            .put_cursor(&SourceName::new("gate"), &cursor, None),
    )
    .unwrap();
}

fn versions(swept: Sweep) -> Vec<String> {
    let Sweep::Polled { announced, .. } = swept else {
        panic!("the source was not polled: {swept:?}");
    };
    announced
        .iter()
        .filter_map(|announced| announced.event.version().map(ToOwned::to_owned))
        .collect()
}

#[test]
fn a_release_its_cursor_forgot_is_never_announced_once_older_than_the_ledger_keeps() {
    let store = healthy();
    begun(&store, ago(400), &[]);
    let body = dated(&[("v3", 10), ("v2", 100), ("v1", 200)]);
    let mut answers = vec![(RELEASES, 200, body.as_str()), REPOSITORY];
    answers.extend(announced());
    assert_eq!(
        versions(swept(&config(""), &store, &Script::answering(&answers))),
        ["v3"]
    );
    assert_eq!(cursor(&store).unwrap().seen, seen(&["v3", "v2", "v1"]));
}

#[test]
fn a_route_added_later_is_never_offered_a_release_older_than_the_source_s_first_find() {
    let store = healthy();
    begun(&store, ago(5), &["v2"]);
    let mut config = config("");
    let mut added = config.routes[0].clone();
    added.route.id = herald_core::RouteId::new("added");
    config.routes.push(added);
    let body = dated(&[("v2", 5), ("v1", 20)]);
    let answers = [(RELEASES, 200, body.as_str()), REPOSITORY];
    assert_eq!(
        versions(swept(&config, &store, &Script::answering(&answers))),
        Vec::<String>::new()
    );
    assert_eq!(
        cursor(&store).unwrap().seen,
        [
            Identity::new("github.com/1/v2"),
            Identity::new("github.com/1/v1")
        ]
    );
}
