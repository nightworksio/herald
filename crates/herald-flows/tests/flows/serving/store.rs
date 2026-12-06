//! The store a Worker keeps, served at `/herald/store` to a token
//! `[store] tokens` holds and to no `[status]` token: only herald's own
//! statements, run in one transaction of the Worker's database, every
//! reply uncached (ADR-0119).

use herald_ports::{Changed, Value};
use herald_testing::ScriptedSql;

use super::*;

const TOKEN: &str = "store-reader";
const STATUS: &str = "status-reader";
const READ: &str = "SELECT body, epoch, version FROM herald_records WHERE path = ?1";

fn tokened() -> Config {
    let text = format!(
        "{}[status]\ntokens = [\"sha256:{}\"]\n",
        config_text().replacen(
            "kind = \"sqlite\"",
            &format!(
                "kind = \"d1\"\ntokens = [\"sha256:{}\"]",
                herald_core::digest(TOKEN)
            ),
            1
        ),
        herald_core::digest(STATUS)
    );
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn keeping(sql: ScriptedSql) -> World {
    World::with(tokened(), Script::default()).keeping(sql)
}

fn asked(sql: &str) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"statements": [
        {"sql": sql, "params": ["ledger/a.json"], "answers": "rows"},
    ]}))
    .unwrap()
}

fn posted<'a>(headers: &'a [(&'a str, &'a str)], body: &'a [u8]) -> Inbound<'a> {
    Inbound {
        method: "POST",
        headers,
        body,
        ..get("/herald/store")
    }
}

const BEARER: [(&str, &str); 2] = [
    ("Host", "herald.example"),
    ("Authorization", "Bearer store-reader"),
];

fn uncached(answered: &Answered) {
    for (name, value) in herald_pages::HEADERS {
        let held = answered
            .reply
            .headers
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, held)| held.as_str());
        assert_eq!(held, Some(value), "{name}: {answered:?}");
    }
}

#[test]
fn a_store_token_runs_herald_s_statements_in_the_worker_s_database() {
    let world = keeping(ScriptedSql::default().answering(Ok(vec![Changed {
        rows: vec![vec![
            Value::Text("{}".to_owned()),
            Value::Text("e".to_owned()),
            Value::Integer(4),
        ]],
        changed: 0,
    }])));
    let body = asked(READ);
    let answered = world.answer(&posted(&BEARER, &body));
    assert_eq!(
        said(&answered),
        (
            200,
            "application/json",
            r#"{"answers":[{"rows":[["{}","e",4]],"changed":0}]}"#.to_owned()
        )
    );
    uncached(&answered);
    let sent = world.kept.as_ref().unwrap().sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0][0].sql, READ);
}

#[test]
fn the_store_is_refused_without_a_store_token_even_to_a_status_token_and_runs_nothing() {
    let world = keeping(ScriptedSql::default());
    let body = asked(READ);
    for headers in [
        &[("Host", "herald.example")][..],
        &[
            ("Host", "herald.example"),
            ("Authorization", "Bearer someone-else"),
        ],
        &[
            ("Host", "herald.example"),
            ("Authorization", "Bearer status-reader"),
        ],
    ] {
        let answered = world.answer(&posted(headers, &body));
        assert_eq!(answered.reply.status, 401, "{answered:?}");
        assert_eq!(
            answered.refused.as_deref(),
            Some("the store was asked for with no token [store] tokens holds")
        );
        assert!(
            answered
                .reply
                .headers
                .contains(&("www-authenticate".to_owned(), "Bearer".to_owned()))
        );
        uncached(&answered);
    }
    let fetched = world.answer(&Inbound {
        headers: &BEARER,
        ..get("/herald/store")
    });
    assert_eq!(fetched.reply.status, 405);
    assert_eq!(world.kept.as_ref().unwrap().sent().len(), 0);
}

#[test]
fn a_statement_not_herald_s_or_a_body_that_is_no_transaction_runs_nothing() {
    let world = keeping(ScriptedSql::default());
    let foreign = asked("DELETE FROM herald_records");
    let refused = world.answer(&posted(&BEARER, &foreign));
    assert_eq!(refused.reply.status, 422);
    assert_eq!(
        refused.refused.as_deref(),
        Some("the store ran nothing: a statement is not one herald keeps its records with")
    );
    let unread = world.answer(&posted(&BEARER, b"{}"));
    assert_eq!(unread.reply.status, 400);
    assert!(
        unread.refused.as_deref().is_some_and(
            |why| why.starts_with("the store ran nothing: the body is not a transaction: ")
        ),
        "{unread:?}"
    );
    assert_eq!(world.kept.as_ref().unwrap().sent().len(), 0);
}

#[test]
fn a_run_that_serves_no_store_has_no_such_path() {
    let world = World::with(tokened(), Script::default());
    let body = asked(READ);
    assert_eq!(world.answer(&posted(&BEARER, &body)).reply.status, 404);
}
