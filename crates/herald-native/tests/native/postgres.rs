//! The `postgres` store's records in a real Postgres database, through the
//! conformance suite every store passes. CI hands its Postgres service in
//! `HERALD_TEST_POSTGRES`; elsewhere these tests run only where it is set.

use herald_native::{NativeSql, Timeouts};
use herald_ports::StoreError;
use herald_records::{RecordBackend as _, RecordStore, SqlRecords, Wrote};
use herald_testing::{keyring_conformance, sql_conformance, store_conformance};
use jiff::SignedDuration;
use lunarlight_secret::Secret;
use lunarlight_store::{Answer, Dialect, Sql as _, Statement, Value};
use lunarlight_url::Position;

const URL: &str = "HERALD_TEST_POSTGRES";

const TIMEOUTS: Timeouts = Timeouts {
    connect: SignedDuration::from_secs(10),
    statement: SignedDuration::from_secs(30),
    answer: SignedDuration::from_mins(5),
};

fn url() -> Option<String> {
    let url = std::env::var(URL).ok().filter(|url| !url.is_empty());
    assert!(
        url.is_some() || std::env::var_os("CI").is_none(),
        "{URL} is not set, and CI runs these tests against its Postgres service"
    );
    url
}

/// What a transaction answered, its error as it reads.
fn shown<T>(answered: Result<T, lunarlight_store::StoreError>) -> Result<T, String> {
    answered.map_err(|error| error.to_string())
}

fn statement(sql: &str, params: Vec<Value>) -> Statement {
    if sql.starts_with("SELECT") {
        Statement::query(sql, params)
    } else {
        Statement::change(sql, params)
    }
}

async fn fresh(schema: &str) -> Option<NativeSql> {
    let sql = NativeSql::postgres(&Secret::named(URL, url()?), TIMEOUTS)
        .await
        .unwrap();
    sql.transaction(vec![
        statement(&format!("DROP SCHEMA IF EXISTS {schema} CASCADE"), vec![]),
        statement(&format!("CREATE SCHEMA {schema}"), vec![]),
        statement(&format!("SET search_path TO {schema}"), vec![]),
    ])
    .await
    .unwrap();
    Some(sql)
}

async fn opened(schema: &str) -> Option<SqlRecords<NativeSql>> {
    Some(SqlRecords::open(fresh(schema).await?).await.unwrap())
}

#[tokio::test]
async fn a_postgres_database_keeps_every_record_a_store_keeps() {
    let Some(records) = opened("conformance").await else {
        return;
    };
    store_conformance(&RecordStore::new(records)).await.unwrap();
    let Some(keys) = opened("keyring").await else {
        return;
    };
    keyring_conformance(&RecordStore::new(keys)).await.unwrap();
}

#[tokio::test]
async fn a_postgres_database_and_the_native_database_over_one_pass_the_database_suite() {
    let Some(sql) = fresh("suite").await else {
        return;
    };
    assert_eq!(sql.dialect(), Dialect::Postgres);
    sql_conformance(&sql).await.unwrap();
    let Some(sql) = fresh("native_suite").await else {
        return;
    };
    sql_conformance(&sql).await.unwrap();
}

#[tokio::test]
async fn the_native_database_keeps_a_postgres_database_s_records() {
    let Some(sql) = fresh("native").await else {
        return;
    };
    let sql = sql;
    let records = SqlRecords::open(sql).await.unwrap();
    store_conformance(&RecordStore::new(records)).await.unwrap();
}

#[tokio::test]
async fn a_record_is_replaced_only_as_it_was_read_and_never_takes_a_version_back() {
    let Some(records) = opened("versions").await else {
        return;
    };
    assert_eq!(
        records.write("ledger/a.json", b"{}", None).await,
        Ok(Wrote::Written)
    );
    assert_eq!(
        records.write("ledger/a.json", b"{}", None).await,
        Ok(Wrote::Conflict)
    );
    let first = records.read("ledger/a.json").await.unwrap().unwrap();
    assert_eq!(
        records
            .write("ledger/a.json", b"[1]", Some(&first.token))
            .await,
        Ok(Wrote::Written)
    );
    assert_eq!(
        records
            .write("ledger/a.json", b"[2]", Some(&first.token))
            .await,
        Ok(Wrote::Conflict)
    );
    let second = records.read("ledger/a.json").await.unwrap().unwrap();
    assert_eq!(second.bytes, b"[1]");
    assert_eq!(
        records.remove("ledger/a.json", &first.token).await,
        Ok(Wrote::Conflict)
    );
    assert_eq!(
        records.remove("ledger/a.json", &second.token).await,
        Ok(Wrote::Written)
    );
    assert_eq!(
        records.remove("ledger/a.json", &second.token).await,
        Ok(Wrote::Written)
    );
    assert_eq!(
        records.write("ledger/a.json", b"[3]", None).await,
        Ok(Wrote::Written)
    );
    assert_eq!(
        records
            .write("ledger/a.json", b"[4]", Some(&second.token))
            .await,
        Ok(Wrote::Conflict)
    );
    assert_eq!(
        records
            .write("ledger/a.json", b"[4]", Some(&first.token))
            .await,
        Ok(Wrote::Conflict)
    );
}

#[tokio::test]
async fn a_directory_lists_only_what_lies_beneath_it_in_byte_order() {
    let Some(records) = opened("listing").await else {
        return;
    };
    for path in [
        "subscriptions/slack/p/b.json",
        "subscriptions/slack/p/A.json",
        "subscriptions/slack/p0.json",
        "subscriptions/slack/p_/c.json",
        "subscriptions/slack/p.json",
        "subscriptions/slack/p-q/d.json",
    ] {
        records.write(path, b"{}", None).await.unwrap();
    }
    assert_eq!(
        records.list("subscriptions/slack/p").await.unwrap(),
        [
            "subscriptions/slack/p/A.json",
            "subscriptions/slack/p/b.json"
        ]
    );
}

#[tokio::test]
async fn a_database_a_newer_herald_laid_out_is_refused() {
    let Some(sql) = fresh("newer").await else {
        return;
    };
    sql.transaction(vec![
        statement(
            "CREATE TABLE herald_meta (id INTEGER PRIMARY KEY, layout BIGINT, made BIGINT)",
            vec![],
        ),
        statement("INSERT INTO herald_meta VALUES (1, 3, 0)", vec![]),
    ])
    .await
    .unwrap();
    assert_eq!(
        SqlRecords::open(sql).await.err(),
        Some(StoreError::Corrupt {
            reason: "a newer herald laid the database out; run that herald or a later one"
                .to_owned()
        })
    );
}

#[tokio::test]
async fn each_statement_answers_its_rows_and_the_rows_it_changed() {
    let Some(sql) = fresh("answers").await else {
        return;
    };
    let answers = sql
        .transaction(vec![
            statement("CREATE TABLE t (a BIGINT, b TEXT, c INTEGER)", vec![]),
            statement(
                "INSERT INTO t VALUES ($1, $2, 3), ($1, $3, NULL)",
                vec![Value::Integer(7), Value::Text("x".to_owned()), Value::Null],
            ),
            statement("SELECT a, b, c FROM t ORDER BY b", vec![]),
        ])
        .await
        .unwrap();
    assert_eq!(answers[1].changed, 2);
    assert_eq!(
        answers[2].rows,
        [
            vec![
                Value::Integer(7),
                Value::Text("x".to_owned()),
                Value::Integer(3)
            ],
            vec![Value::Integer(7), Value::Null, Value::Null],
        ]
    );
    let refused = sql
        .transaction(vec![
            statement("INSERT INTO t VALUES (1, 'kept?', 1)", vec![]),
            statement("SELECT 1.5::float8", vec![]),
        ])
        .await;
    assert_eq!(
        shown(refused),
        Err(
            "the store refused: statement 2: a column is of the type float8; cast it to text in the statement"
                .to_owned()
        )
    );
    let count = sql
        .transaction(vec![statement("SELECT count(*) FROM t", vec![])])
        .await
        .unwrap();
    assert_eq!(count[0].rows, [[Value::Integer(2)]]);
    let Err(reason) = shown(sql.transaction(vec![statement("NOT SQL", vec![])]).await) else {
        panic!("a statement that is no SQL is refused");
    };
    assert!(reason.contains("syntax error"), "{reason}");
}

#[tokio::test]
async fn a_column_of_a_type_herald_does_not_read_is_refused_and_its_transaction_keeps_nothing() {
    let Some(sql) = fresh("kinds").await else {
        return;
    };
    let unread = |place: usize, kind: &str| {
        Err(format!(
            "the store refused: statement {place}: a column is of the type {kind}; cast it to text in the statement"
        ))
    };
    for (selected, kind) in [
        ("7::int2", "int2"),
        ("'ab'::char(3)", "bpchar"),
        ("'n'::name", "name"),
        ("'\\x00'::bytea", "bytea"),
    ] {
        let refused = sql
            .transaction(vec![statement(&format!("SELECT {selected}"), vec![])])
            .await;
        assert_eq!(shown(refused), unread(1, kind), "{selected}");
    }
    sql.transaction(vec![statement("CREATE TABLE t (a BIGINT)", vec![])])
        .await
        .unwrap();
    let refused = sql
        .transaction(vec![
            statement("INSERT INTO t VALUES (1)", vec![]),
            statement("SELECT '\\x00'::bytea", vec![]),
        ])
        .await;
    assert_eq!(shown(refused), unread(2, "bytea"));
    let count = sql
        .transaction(vec![statement("SELECT count(*) FROM t", vec![])])
        .await
        .unwrap();
    assert_eq!(count[0].rows, [[Value::Integer(0)]]);
}

#[tokio::test]
async fn a_url_that_does_not_disable_tls_is_reached_over_tls_alone() {
    let Some(url) = url() else {
        return;
    };
    let base = url.replace("sslmode=disable", "").replace("?&", "?");
    let base = base.trim_end_matches(['?', '&']);
    for plain in [
        base.to_owned(),
        format!("{base}?sslmode=prefer"),
        format!("{base}?application_name=sslmode"),
    ] {
        let Err(reason) =
            shown(NativeSql::postgres(&Secret::named(URL, plain.as_str()), TIMEOUTS).await)
        else {
            panic!("a server without TLS is refused for {plain}");
        };
        assert!(
            reason.contains("TLS") || reason.contains("tls") || reason.contains("SSL"),
            "{plain}: {reason}"
        );
    }
    assert_eq!(
        shown(NativeSql::postgres(&Secret::named(URL, "not a url"), TIMEOUTS).await).err(),
        Some(format!(
            "the store's address could not be read: [REDACTED:{URL}] is not the address of a database"
        ))
    );
}

fn as_role(url: &str, role: &str) -> String {
    let url = lunarlight_url::Url::parse(url).unwrap();
    let before = url.expose_slice(..Position::BeforeUsername).unwrap();
    match url.userinfo() {
        Some(_) => format!(
            "{before}{role}{}",
            url.expose_slice(Position::AfterUsername..).unwrap()
        ),
        None => format!(
            "{before}{role}@{}",
            url.expose_slice(Position::BeforeHost..).unwrap()
        ),
    }
}

async fn ran(sql: &NativeSql, text: &str) -> Result<Vec<Answer>, String> {
    shown(sql.transaction(vec![statement(text, vec![])]).await)
}

/// The answer to the first transaction once the connection's closing
/// has been seen: a transaction already on the closed connection fails
/// with what the database said, and is never run again.
async fn after_closing(sql: &NativeSql) -> Result<Vec<Answer>, String> {
    for _ in 0..100 {
        let answered = ran(sql, "SELECT 1").await;
        match &answered {
            Err(reason) if !reason.contains(": the connection ended (") => {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            _ => return answered,
        }
    }
    panic!("the closed connection was never seen");
}

fn ended(role: &str) -> String {
    format!(
        "SELECT count(pg_terminate_backend(pid, 10000)) FROM pg_stat_activity WHERE usename = '{role}'"
    )
}

fn refused(role: &str) -> Result<Vec<Answer>, String> {
    Err(format!(
        "the store refused: the connection ended (terminating connection due to administrator command (error 57P01)) and could not be made again: role \"{role}\" is not permitted to log in (error 28000)"
    ))
}

async fn reconnecting(role: &str) -> Option<(NativeSql, NativeSql)> {
    let url = url()?;
    let admin = NativeSql::postgres(&Secret::named(URL, url.clone()), TIMEOUTS)
        .await
        .unwrap();
    ran(&admin, &format!("DROP ROLE IF EXISTS {role}"))
        .await
        .unwrap();
    ran(&admin, &format!("CREATE ROLE {role} LOGIN"))
        .await
        .unwrap();
    let sql = NativeSql::postgres(&Secret::named(URL, as_role(&url, role)), TIMEOUTS)
        .await
        .unwrap();
    Some((admin, sql))
}

async fn dropped(admin: &NativeSql, sql: NativeSql, role: &str) {
    drop(sql);
    ran(admin, &ended(role)).await.unwrap();
    ran(admin, &format!("DROP ROLE {role}")).await.unwrap();
}

#[tokio::test]
async fn a_connection_the_database_closed_between_statements_is_made_again_or_said_why_not() {
    let role = "herald_reconnecting";
    let Some((admin, sql)) = reconnecting(role).await else {
        return;
    };
    ran(&admin, &ended(role)).await.unwrap();
    assert_eq!(
        after_closing(&sql).await.unwrap()[0].rows,
        [[Value::Integer(1)]]
    );
    ran(&admin, &format!("ALTER ROLE {role} NOLOGIN"))
        .await
        .unwrap();
    ran(&admin, &ended(role)).await.unwrap();
    for _ in 0..2 {
        assert_eq!(after_closing(&sql).await, refused(role));
    }
    ran(&admin, &format!("ALTER ROLE {role} LOGIN"))
        .await
        .unwrap();
    assert!(ran(&sql, "SELECT 1").await.is_ok());
    dropped(&admin, sql, role).await;
}

#[tokio::test]
async fn a_connection_the_database_closed_during_a_statement_is_said_why_as_between_statements() {
    let role = "herald_interrupted";
    let Some((admin, sql)) = reconnecting(role).await else {
        return;
    };
    ran(&admin, &format!("ALTER ROLE {role} NOLOGIN"))
        .await
        .unwrap();
    let sleeping = format!(
        "SELECT count(*) FROM pg_stat_activity WHERE usename = '{role}' AND wait_event = 'PgSleep'"
    );
    let (statement, ()) = tokio::join!(ran(&sql, "SELECT pg_sleep(20)::text"), async {
        for _ in 0..500 {
            if ran(&admin, &sleeping).await.unwrap()[0].rows == [[Value::Integer(1)]] {
                ran(&admin, &ended(role)).await.unwrap();
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the statement never ran");
    });
    assert_eq!(
        statement,
        Err(
            "the store could not be reached: statement 1: terminating connection due to administrator command (error 57P01)"
                .to_owned()
        )
    );
    assert_eq!(after_closing(&sql).await, refused(role));
    ran(&admin, &format!("ALTER ROLE {role} LOGIN"))
        .await
        .unwrap();
    dropped(&admin, sql, role).await;
}

#[tokio::test]
async fn a_statement_that_runs_past_its_timeout_is_cancelled() {
    let Some(url) = url() else {
        return;
    };
    let timeouts = Timeouts {
        statement: SignedDuration::from_millis(200),
        ..TIMEOUTS
    };
    let separator = if url.contains('?') { '&' } else { '?' };
    let with_options = format!("{url}{separator}options=-c%20lock_timeout%3D1234");
    let sql = NativeSql::postgres(&Secret::named(URL, with_options), timeouts)
        .await
        .unwrap();
    assert_eq!(format!("{sql:?}"), "Postgres(Postgres { .. })");
    assert_eq!(
        ran(&sql, "SELECT current_setting('lock_timeout')")
            .await
            .unwrap()[0]
            .rows,
        [[Value::Text("1234ms".to_owned())]]
    );
    let Err(reason) = ran(&sql, "SELECT pg_sleep(2)::text").await else {
        panic!("a statement past its timeout is cancelled");
    };
    assert!(
        reason.ends_with("canceling statement due to statement timeout (error 57014)"),
        "{reason}"
    );
    assert!(ran(&sql, "SELECT 1").await.is_ok());
}

#[tokio::test]
async fn a_database_that_says_nothing_past_the_answer_bound_is_given_up_on_and_made_again() {
    let Some(url) = url() else {
        return;
    };
    let timeouts = Timeouts {
        answer: SignedDuration::from_millis(300),
        ..TIMEOUTS
    };
    let sql = NativeSql::postgres(&Secret::named(URL, url), timeouts)
        .await
        .unwrap();
    assert_eq!(
        ran(&sql, "SELECT pg_sleep(2)::text").await,
        Err("the store could not be reached: the database did not answer within 300 ms".to_owned())
    );
    assert!(ran(&sql, "SELECT 1").await.is_ok());
}
