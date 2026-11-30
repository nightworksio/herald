//! A rule's nudges of a pull request a press snoozed wait until the snooze
//! ends (ADR-0098).

use herald_ports::Actions as _;

use super::*;

#[test]
fn a_pull_request_a_press_snoozed_is_not_nudged_until_its_snooze_ends() {
    let config = config(RULE);
    let store = healthy();
    let snoozed = herald_core::Snoozed {
        key: herald_core::SnoozeKey {
            rule: "waiting".to_owned(),
            host: "github.com".to_owned(),
            repository: "o/open".to_owned(),
            number: 1,
        },
        until: hours(2),
        by: "bo".to_owned(),
    };
    pollster::block_on(store.inner.put_snoozed(&snoozed, None)).unwrap();
    let read = (
        GRAPHQL,
        200,
        page("Change", "PUBLIC", "2026-10-30T11:00:00Z"),
    );
    let quiet = Script::answering(&[(read.0, read.1, &read.2)]);
    let swept = round(&config, &store, &quiet, NOON);
    assert_eq!(announced(&swept[0]), []);
    let woken = Script::answering(&[(read.0, read.1, &read.2), POSTED]);
    let swept = round(&config, &store, &woken, hours(2));
    assert_eq!(announced(&swept[0])[0].1, [("nudges".to_owned(), true)]);
    for fault in [Fault::ReadsActions, Fault::KeepsNoActions] {
        let unread = Failing { fault, ..healthy() };
        let read_anyway = Script::answering(&[(read.0, read.1, &read.2), POSTED]);
        let swept = round(&config, &unread, &read_anyway, NOON);
        assert_eq!(
            announced(&swept[0])[0].1,
            [("nudges".to_owned(), true)],
            "{fault:?}"
        );
    }
}
