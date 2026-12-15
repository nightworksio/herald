//! The database and store conformance suites over Spin's own databases,
//! built only with the `conformance` feature, for testing a host:
//! `/conformance/sqlite` runs them over Spin's SQLite database `default`,
//! `/conformance/postgres` over the Postgres database `HERALD_TEST_POSTGRES`
//! names.

use herald_core::{media, status};
use herald_flows::Reply;
use herald_records::SqlRecords;
use herald_testing::{sql_conformance, store_conformance};
use jiff::SignedDuration;
use lunarlight_secret::Secret;
use lunarlight_store::{Sql as _, Statement};
use lunarlight_store_spin::SpinPostgres;

use super::spin::SpinSql;

const URL: &str = "HERALD_TEST_POSTGRES";

fn plain(status: u16, body: impl Into<String>) -> Reply {
    Reply {
        status,
        kind: media::TEXT,
        body: body.into().into_bytes(),
        retry_after: None,
        headers: Vec::new(),
    }
}

/// A failing statement's error, which a rollback must not hide.
async fn failure_kept(sql: &SpinSql) -> Result<(), String> {
    match sql
        .transaction(vec![Statement::change("NOT SQL", vec![])])
        .await
    {
        Err(error)
            if error
                .said()
                .is_some_and(|said| said.message().expose().contains("syntax")) =>
        {
            Ok(())
        }
        answered => Err(format!("a statement that is not SQL answered {answered:?}")),
    }
}

async fn conforms(sql: SpinSql) -> Result<(), String> {
    failure_kept(&sql).await?;
    sql_conformance(&sql)
        .await
        .map_err(|failure| failure.to_string())?;
    let store = SqlRecords::kept(sql, herald_ports::RecordOptions::default())
        .await
        .map_err(|error| error.to_string())?;
    store_conformance(&store)
        .await
        .map_err(|failure| failure.to_string())
}

/// The suite's answer for `path`, or `None` where it names none.
pub(super) async fn answered(path: &str) -> Option<Reply> {
    let sql = match path {
        "/conformance/sqlite" => SpinSql::sqlite("default", SignedDuration::from_secs(5)),
        "/conformance/postgres" => match std::env::var(URL) {
            Ok(url) => SpinSql::postgres(SpinPostgres::new(&Secret::named(URL, url))),
            Err(_) => return Some(plain(status::SERVER_ERROR, format!("{URL} is not set"))),
        },
        _ => return None,
    };
    Some(match conforms(sql).await {
        Ok(()) => plain(status::OK, "conforms"),
        Err(failure) => plain(status::SERVER_ERROR, failure),
    })
}
