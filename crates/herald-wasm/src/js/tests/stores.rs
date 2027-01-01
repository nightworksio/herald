use super::*;

/// Asserts that `sql` answers a query with each kind of value, under its
/// columns' names, and a change with how many rows it `changed`.
async fn answers_each_kind(sql: &impl Sql, changed: u64) {
    let answered = sql
        .transaction(vec![
            Statement::query(
                "SELECT ?1, ?2, ?3",
                vec![Value::Null, Value::Integer(-5), Value::Text("t".to_owned())],
            ),
            Statement::change("UPDATE t SET a = 1", vec![]),
        ])
        .await
        .unwrap();
    assert_eq!(
        answered,
        [
            Answer::named(
                ["c0", "c1", "c2"],
                vec![vec![
                    Value::Null,
                    Value::Integer(-5),
                    Value::Text("t".to_owned()),
                ]]
            ),
            Answer::changed(changed),
        ]
    );
}

#[wasm_bindgen_test]
async fn a_durable_object_is_reached_from_the_worker_through_lunarlight_s_store_and_another_database_is_refused()
 {
    let hosted = hosted();
    let sql = hosted
        .sql(SqlAt::DurableObject {
            binding: "KEPT",
            object: "herald",
        })
        .await
        .unwrap();
    assert_eq!(sql.dialect(), Dialect::Sqlite);
    answers_each_kind(&sql, 1).await;
    assert_eq!(
        sql.transaction(vec![Statement::query(
            "SELECT ?1",
            vec![Value::Integer(1_i64 << 60)]
        )])
        .await
        .map_err(|error| error.failed()),
        Err(lunarlight_store::FailedKind::Refused)
    );
    let refused = hosted
        .sql(SqlAt::Sqlite {
            file: std::path::Path::new("herald.sqlite"),
            busy: jiff::SignedDuration::from_secs(5),
        })
        .await;
    assert_eq!(refused.err().as_deref(), Some("no sqlite here"));
    assert!(
        hosted
            .kv(KvAt::FastlyKv {
                store: "herald",
                tombstone: jiff::SignedDuration::from_hours(1)
            })
            .await
            .is_err()
    );
}

#[wasm_bindgen_test]
async fn a_durable_object_s_own_storage_runs_statements_through_lunarlight_s_store_and_refuses_bytes()
 {
    let inside = hosted()
        .sql(SqlAt::DurableObject {
            binding: "KEPT",
            object: "inside",
        })
        .await
        .unwrap();
    assert_eq!(inside.dialect(), Dialect::Sqlite);
    assert_eq!(
        inside
            .transaction(vec![Statement::query(
                "SELECT ?1, ?2",
                vec![Value::Integer(7), Value::Text("t".to_owned())],
            )])
            .await
            .unwrap(),
        [Answer::named(
            ["c0", "c1"],
            vec![vec![Value::Integer(7), Value::Text("t".to_owned())]]
        )]
    );
    assert_eq!(
        inside
            .transaction(vec![Statement::query(
                "SELECT ?1",
                vec![Value::Bytes(vec![1])]
            )])
            .await
            .map_err(|error| error.to_string()),
        Err("the store refused: a value is bytes, which herald binds and reads none of".to_owned())
    );
}

#[wasm_bindgen_test]
fn the_object_answers_a_worker_s_statements_in_lunarlight_s_wire_and_refuses_what_is_none() {
    let asked =
        js_sys::JSON::parse(r#"[{"sql":"SELECT ?1","params":[7],"answers":"rows"}]"#).unwrap();
    let answered = super::super::herald::answer(storage(), &asked);
    assert_eq!(
        js_sys::JSON::stringify(&answered).unwrap(),
        r#"{"answers":[{"names":["c0"],"rows":[[7]],"changed":0}]}"#
    );
    let refused = super::super::herald::answer(storage(), &JsValue::from_str("none"));
    assert_eq!(
        member(&refused, "failed").as_string().as_deref(),
        Some("refused")
    );
}

#[wasm_bindgen_test]
async fn a_d1_binding_runs_statements_through_lunarlight_s_d1_store_and_refuses_a_fraction_and_bytes()
 {
    let hosted = hosted();
    let d1 = hosted.sql(SqlAt::D1("HERALD_DB")).await.unwrap();
    assert_eq!(d1.dialect(), Dialect::Sqlite);
    answers_each_kind(&d1, 3).await;
    assert_eq!(
        d1.transaction(vec![Statement::query(
            "SELECT ?1, 1.5 AS fraction",
            vec![Value::Integer(1)]
        )])
        .await
        .map_err(|error| error.to_string()),
        Err(
            "the store refused: statement 1: a column holds a fraction; cast it to text in the statement"
                .to_owned()
        )
    );
    assert_eq!(
        d1.transaction(vec![Statement::query(
            "SELECT ?1",
            vec![Value::Bytes(vec![1])]
        )])
        .await
        .map_err(|error| error.to_string()),
        Err("the store refused: a value is bytes, which herald binds and reads none of".to_owned())
    );
}

#[wasm_bindgen_test]
fn a_database_is_asked_for_with_its_waits_in_milliseconds() {
    let file = std::path::Path::new("herald.sqlite");
    let sqlite = sql_at(SqlAt::Sqlite {
        file,
        busy: jiff::SignedDuration::from_secs(5),
    });
    assert_eq!(
        member(&sqlite, "file").as_string().as_deref(),
        Some("herald.sqlite")
    );
    assert_eq!(member(&sqlite, "busy").as_f64(), Some(5_000.0));
    let url = lunarlight_secret::Secret::named("HERALD_POSTGRES_URL", "postgres://db/herald");
    let postgres = sql_at(SqlAt::Postgres {
        url: &url,
        connect: jiff::SignedDuration::from_secs(10),
        statement: jiff::SignedDuration::from_mins(2),
        answer: jiff::SignedDuration::from_mins(5),
    });
    assert_eq!(
        member(&postgres, "kind").as_string().as_deref(),
        Some("postgres")
    );
    assert_eq!(member(&postgres, "connect").as_f64(), Some(10_000.0));
    assert_eq!(member(&postgres, "statement").as_f64(), Some(120_000.0));
    assert_eq!(member(&postgres, "answer").as_f64(), Some(300_000.0));
    let endless = sql_at(SqlAt::Sqlite {
        file,
        busy: jiff::SignedDuration::MAX,
    });
    assert!(member(&endless, "busy").is_undefined());
}

#[wasm_bindgen_test]
async fn a_key_value_store_the_host_offers_passes_the_key_value_suite() {
    let kv = hosted().kv(KvAt::DenoKv(None)).await.unwrap();
    assert_eq!(kv_conformance(&kv).await, Ok(()));
}

#[wasm_bindgen_test]
async fn a_key_value_store_the_host_offers_keeps_every_record_a_store_keeps() {
    let kv = hosted().kv(KvAt::DenoKv(None)).await.unwrap();
    let store = KvRecords::kept(kv, None, herald_ports::RecordOptions::default());
    store_conformance(&store).await.unwrap();
}

#[wasm_bindgen_test]
async fn a_key_value_store_deletes_only_at_the_stamp_it_was_given() {
    let kv = hosted().kv(KvAt::DenoKv(None)).await.unwrap();
    let key = ["held".to_owned()];
    let stamp = kv
        .set_if(&key, b"value".to_vec(), None)
        .await
        .unwrap()
        .unwrap();
    let stale = Versionstamp("stale".to_owned());
    assert_eq!(kv.delete_if(&key, stale).await, Ok(false));
    assert_eq!(kv.delete_if(&key, stamp).await, Ok(true));
    assert_eq!(kv.get(&key).await, Ok(None));
}

#[wasm_bindgen_test]
async fn a_host_s_own_database_is_handed_each_kind_of_value_as_javascript_writes_it() {
    let url = lunarlight_secret::Secret::named("HERALD_POSTGRES_URL", "postgres://db/herald");
    let wait = jiff::SignedDuration::from_secs(10);
    let hosted = hosted();
    let sql = hosted
        .sql(SqlAt::Postgres {
            url: &url,
            connect: wait,
            statement: wait,
            answer: wait,
        })
        .await
        .unwrap();
    assert_eq!(sql.dialect(), Dialect::Postgres);
    let values = vec![
        Value::Null,
        Value::Integer(-5),
        Value::Integer(1_i64 << 60),
        Value::Text("t".to_owned()),
    ];
    let answered = sql
        .transaction(vec![Statement::query(
            "SELECT $1, $2, $3, $4",
            values.clone(),
        )])
        .await
        .unwrap();
    let mut row = vec![Value::Text("null number bigint string".to_owned())];
    row.extend(values);
    assert_eq!(answered[0].rows, [row]);
}
