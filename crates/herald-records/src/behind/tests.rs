use herald_testing::{ScriptedHttp, ScriptedSql};
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;

use lunarlight_store::FailedKind;

use super::*;

const URL: &str = "https://herald.example/store";

fn read(path: &str) -> Statement {
    Statement::query(Dialect::Sqlite.read(), vec![Value::Text(path.to_owned())])
}

fn answered(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body.as_bytes().to_vec())
}

fn behind(answers: Vec<Response>) -> Behind<ScriptedHttp> {
    Behind::new(
        ScriptedHttp::new(answers),
        URL,
        Secret::named("HERALD_STORE_TOKEN", "t0ken"),
    )
}

#[test]
fn a_transaction_is_one_request_carrying_its_statements_and_reads_back_each_answer() {
    let sent = behind(vec![answered(
        200,
        r#"{"answers":[{"rows":[["{}","e",3],[null,"",-1]],"changed":0}]}"#,
    )]);
    let answers = pollster::block_on(sent.transaction(vec![read("ledger/a.json")])).unwrap();
    assert_eq!(
        answers,
        [Answer {
            names: Vec::new(),
            rows: vec![
                vec![
                    Value::Text("{}".to_owned()),
                    Value::Text("e".to_owned()),
                    Value::Integer(3)
                ],
                vec![Value::Null, Value::Text(String::new()), Value::Integer(-1)],
            ],
            changed: 0,
        }]
    );
    let requests = sent.http.requests();
    let [request] = requests.as_slice() else {
        panic!("one transaction is one request: {requests:?}");
    };
    assert_eq!(
        (request.method, request.url.redacted()),
        (Method::Post, URL.to_owned())
    );
    assert!(request.sealed);
    let shown = request.to_string();
    assert!(
        shown.contains("Authorization: Bearer [REDACTED:HERALD_STORE_TOKEN]"),
        "{shown}"
    );
    assert!(shown.contains("Content-Type: application/json"), "{shown}");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&request.body).unwrap(),
        serde_json::json!({"statements": [{
            "sql": "SELECT body, epoch, version FROM herald_records WHERE path = ?1",
            "params": ["ledger/a.json"],
            "answers": "rows",
        }]})
    );
}

#[test]
fn a_refusal_a_body_that_is_no_answer_or_a_short_answer_is_the_database_unavailable() {
    let refused = |answer: Response| {
        pollster::block_on(behind(vec![answer]).transaction(vec![read("a")])).unwrap_err()
    };
    assert_eq!(
        refused(answered(401, "herald does not take this request\n")),
        StoreError::unavailable(format!(
            "the store endpoint {URL} answered 401: herald does not take this request; {UNTOKENED}"
        ))
    );
    assert_eq!(
        refused(answered(404, "herald has no such path")),
        StoreError::unavailable(format!(
            "the store endpoint {URL} answered 404: herald has no such path; {UNFRONTED}"
        ))
    );
    let long = "x".repeat(SHOWN * 2);
    assert_eq!(
        refused(answered(503, &long)),
        StoreError::unavailable(format!(
            "the store endpoint {URL} answered 503: {}",
            "x".repeat(SHOWN)
        ))
    );
    let unread = refused(answered(200, "<html>"));
    let reason = unread.reason();
    assert_eq!(unread.failed(), FailedKind::Unavailable);
    assert!(
        reason.starts_with(&format!(
            "the store endpoint {URL} answered no transaction: "
        )),
        "{reason}"
    );
    assert_eq!(
        refused(answered(200, r#"{"answers":[]}"#)),
        StoreError::unavailable(format!(
            "the store endpoint {URL} answered 0 statements of 1"
        ))
    );
    let unreached =
        pollster::block_on(behind(Vec::new()).transaction(vec![read("a")])).unwrap_err();
    let reason = unreached.reason();
    assert_eq!(unreached.failed(), FailedKind::Unavailable);
    assert!(
        reason.starts_with(&format!("the store endpoint {URL} could not be reached: ")),
        "{reason}"
    );
}

#[test]
fn the_endpoint_runs_herald_s_statements_in_one_transaction_and_answers_each() {
    let sql = ScriptedSql::default().answering(Ok(vec![
        Answer {
            names: vec!["record".to_owned(), "etag".to_owned(), "version".to_owned()],
            rows: vec![vec![
                Value::Text("{}".to_owned()),
                Value::Null,
                Value::Integer(2),
            ]],
            changed: 0,
        },
        Answer {
            names: Vec::new(),
            rows: Vec::new(),
            changed: 1,
        },
    ]));
    let served = Served { sql: &sql };
    let written = Statement::change(
        Dialect::Sqlite.made(),
        vec![Value::Text("a".to_owned()), Value::Text("{}".to_owned())],
    );
    let asked = serde_json::to_vec(&Transaction {
        statements: vec![
            Wired::try_from(read("a")).unwrap(),
            Wired::try_from(written.clone()).unwrap(),
        ],
    })
    .unwrap();
    let answer = pollster::block_on(served.answer(&asked)).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&answer).unwrap(),
        serde_json::json!({"answers": [
            {"rows": [["{}", null, 2]], "changed": 0},
            {"rows": [], "changed": 1},
        ]})
    );
    assert_eq!(sql.sent(), [vec![read("a"), written]]);
}

#[test]
fn the_endpoint_runs_nothing_for_a_statement_not_herald_s_or_a_body_that_is_no_transaction() {
    let sql = ScriptedSql::default();
    let served = Served { sql: &sql };
    let foreign = serde_json::json!({"statements": [
        {"sql": "SELECT body, epoch, version FROM herald_records WHERE path = ?1", "params": ["a"], "answers": "rows"},
        {"sql": "DROP TABLE herald_records", "params": [], "answers": "changes"},
    ]});
    let refused = pollster::block_on(served.answer(&serde_json::to_vec(&foreign).unwrap()));
    assert_eq!(refused, Err(Unserved::Foreign));
    assert_eq!(Unserved::Foreign.status(), status::UNPROCESSABLE);
    assert_eq!(
        Unserved::Foreign.to_string(),
        "a statement is not one herald keeps its records with"
    );
    let postgres_sql = ScriptedSql::speaking(Dialect::Postgres);
    let postgres = Served { sql: &postgres_sql };
    let sqlite = serde_json::to_vec(&Transaction {
        statements: vec![Wired::try_from(read("a")).unwrap()],
    })
    .unwrap();
    assert_eq!(
        pollster::block_on(postgres.answer(&sqlite)),
        Err(Unserved::Foreign)
    );
    for unread in [
        &b"not json"[..],
        br#"{"statements":[{"sql":"x","params":[1.5],"answers":"rows"}]}"#,
        br#"{"statements":[],"more":1}"#,
        br#"{"statements":[{"sql":"x","params":[],"answers":"all"}]}"#,
    ] {
        let refused = pollster::block_on(served.answer(unread)).unwrap_err();
        assert!(matches!(refused, Unserved::Unread(_)), "{refused:?}");
        assert_eq!(refused.status(), status::BAD_REQUEST);
        assert!(
            refused
                .to_string()
                .starts_with("the body is not a transaction: "),
            "{refused}"
        );
    }
    assert_eq!(sql.sent().len(), 0);
}

#[test]
fn a_database_the_endpoint_cannot_reach_is_answered_unavailable() {
    let sql = ScriptedSql::default().answering(Err(StoreError::unavailable("locked")));
    let served = Served { sql: &sql };
    let asked = serde_json::to_vec(&Transaction {
        statements: vec![Wired::try_from(read("a")).unwrap()],
    })
    .unwrap();
    let refused = pollster::block_on(served.answer(&asked)).unwrap_err();
    assert_eq!(refused.status(), status::UNAVAILABLE);
    assert_eq!(
        refused.to_string(),
        "the store could not be reached: locked"
    );
}

#[test]
fn bytes_are_neither_sent_to_the_endpoint_nor_answered_by_it() {
    let bytes = Statement::query(Dialect::Sqlite.read(), vec![Value::Bytes(b"a".to_vec())]);
    let unsent = pollster::block_on(behind(Vec::new()).transaction(vec![bytes])).unwrap_err();
    assert_eq!(unsent, StoreError::refused(BYTES));
    let sql = ScriptedSql::default().answering(Ok(vec![Answer::rows(vec![vec![Value::Bytes(
        b"{}".to_vec(),
    )]])]));
    let served = Served { sql: &sql };
    let asked = serde_json::to_vec(&Transaction {
        statements: vec![Wired::try_from(read("a")).unwrap()],
    })
    .unwrap();
    assert_eq!(
        pollster::block_on(served.answer(&asked)),
        Err(Unserved::Refused(StoreError::refused(BYTES)))
    );
}

#[test]
fn a_store_endpoint_s_database_speaks_sqlite() {
    assert_eq!(behind(Vec::new()).dialect(), Dialect::Sqlite);
}

#[test]
fn every_statement_the_records_run_is_one_the_endpoint_takes() {
    for dialect in [Dialect::Sqlite, Dialect::Postgres] {
        let statements = dialect.statements();
        assert_eq!(statements.len(), 10);
        for statement in [
            dialect.read(),
            dialect.listed(),
            dialect.made(),
            dialect.replaced(),
            dialect.removed(),
            dialect.versioned(),
            dialect.laid(),
            dialect.records().to_owned(),
        ] {
            assert!(statements.contains(&statement), "{statement}");
        }
    }
}

#[test]
fn a_store_behind_or_served_shows_where_and_how_and_never_its_token_or_database() {
    assert_eq!(
        format!("{:?}", behind(Vec::new())),
        format!("Behind {{ url: {URL:?}, .. }}")
    );
    let sql = ScriptedSql::default();
    let served = Served { sql: &sql };
    assert_eq!(format!("{served:?}"), "Served { dialect: Sqlite, .. }");
}
