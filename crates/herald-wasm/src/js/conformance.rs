//! The conformance suites run over a host's own databases and key-value
//! stores: built only with the `conformance` feature, for testing a host.

use herald_records::SqlRecords;
use lunarlight_store::{Dialect, Sql};
use lunarlight_store_d1::D1;
use lunarlight_store_durable_object::{DurableObject, Reached};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

use super::ports::{JsDatabase, JsSql, deno_store};

fn failed(failure: &impl ToString) -> JsError {
    JsError::new(&failure.to_string())
}

/// Runs the conformance suite every store passes over `sql`, a database
/// the host offers through its own `transaction(statements)`.
///
/// # Errors
///
/// Why the store could not open, or the first case it fails.
#[wasm_bindgen]
pub async fn conformance(sql: JsValue) -> Result<(), JsError> {
    let sql = JsSql {
        sql: SendWrapper::new(sql.unchecked_into()),
        dialect: Dialect::Sqlite,
    };
    kept(sql).await
}

/// Runs the conformance suites every database and every store pass over
/// `storage`, a Durable Object's `ctx.storage`, in the object.
///
/// # Errors
///
/// The first case it fails, or why the store could not open.
#[wasm_bindgen(js_name = objectConformance)]
pub async fn object_conformance(storage: JsValue) -> Result<(), JsError> {
    both(JsDatabase::Object(DurableObject::new(storage))).await
}

/// Runs the conformance suites every database and every store pass over
/// the object `name` of `namespace`, a Durable Object binding, from the
/// Worker, through a stub of the object, whose `transaction` answers with
/// [`answer`](super::herald::answer).
///
/// # Errors
///
/// The first case it fails, or why the store could not open.
#[wasm_bindgen(js_name = reachedConformance)]
pub async fn reached_conformance(namespace: JsValue, name: String) -> Result<(), JsError> {
    both(JsDatabase::Reached(Reached::new(namespace, name))).await
}

/// Runs the store suite over `sql`, kept as herald keeps its records.
async fn kept(sql: impl Sql) -> Result<(), JsError> {
    let store = SqlRecords::kept(sql, herald_ports::RecordOptions::default())
        .await
        .map_err(|error| failed(&error))?;
    herald_testing::store_conformance(&store)
        .await
        .map_err(|failure| failed(&failure))
}

/// Runs the database suite over `sql`, and then the store suite.
async fn both(sql: impl Sql) -> Result<(), JsError> {
    herald_testing::sql_conformance(&sql)
        .await
        .map_err(|failure| failed(&failure))?;
    kept(sql).await
}

/// Runs the conformance suite every database passes over `sql`, a database
/// offering `transaction(statements)` whose statements name their
/// parameters as `dialect`, `sqlite` or `postgres`, writes them.
///
/// # Errors
///
/// A dialect herald does not speak, or the first case the database fails.
#[wasm_bindgen(js_name = sqlConformance)]
pub async fn sql_conformance(sql: JsValue, dialect: String) -> Result<(), JsError> {
    let dialect = match dialect.as_str() {
        "sqlite" => Dialect::Sqlite,
        "postgres" => Dialect::Postgres,
        other => return Err(JsError::new(&format!("herald speaks no {other} dialect"))),
    };
    let sql = JsSql {
        sql: SendWrapper::new(sql.unchecked_into()),
        dialect,
    };
    herald_testing::sql_conformance(&sql)
        .await
        .map_err(|failure| failed(&failure))
}

/// Runs the conformance suite every database passes over `d1`, a D1
/// binding, through Lunarlight's D1 store.
///
/// # Errors
///
/// The first case the database fails.
#[wasm_bindgen(js_name = d1Conformance)]
pub async fn d1_conformance(d1: JsValue) -> Result<(), JsError> {
    herald_testing::sql_conformance(&JsDatabase::D1(D1::new(d1)))
        .await
        .map_err(|failure| failed(&failure))
}

/// Runs the conformance suite every key-value store passes over `kv`, a
/// Deno KV store.
///
/// # Errors
///
/// The first case the store fails.
#[wasm_bindgen(js_name = kvConformance)]
pub async fn kv_conformance(kv: JsValue) -> Result<(), JsError> {
    herald_testing::kv_conformance(&deno_store(kv))
        .await
        .map_err(|failure| failed(&failure))
}
