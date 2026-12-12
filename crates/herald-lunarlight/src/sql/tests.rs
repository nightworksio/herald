use std::future::{Future, ready};

use herald_ports::Value;
use lunarlight_store::{Answer, Dialect, StoreError};

use super::*;
use crate::Unbridged;

#[derive(Debug)]
struct Lunarlights;

impl lunarlight_store::Sql for Lunarlights {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        statements: Vec<lunarlight_store::Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        ready(
            statements
                .into_iter()
                .map(|statement| match statement.sql.as_str() {
                    "REFUSED" => Err(StoreError::refused("statement 1: no such table: t")),
                    "BYTES" => Ok(Answer::rows(vec![vec![lunarlight_store::Value::Bytes(
                        vec![1],
                    )]])),
                    _ => Ok(Answer {
                        rows: vec![statement.params],
                        changed: 2,
                    }),
                })
                .collect(),
        )
    }
}

#[test]
fn a_lunarlight_database_runs_herald_s_statements_and_answers_as_herald_s() {
    let sql = Herald(Lunarlights);
    let asked = Statement::change("UPDATE t SET a = ?1", vec![Value::Integer(-5)]);
    assert_eq!(
        pollster::block_on(sql.transaction(vec![asked])),
        Ok(vec![Changed {
            rows: vec![vec![Value::Integer(-5)]],
            changed: 2,
        }])
    );
    assert_eq!(pollster::block_on(sql.transaction(vec![])), Ok(vec![]));
}

#[test]
fn what_a_lunarlight_database_refuses_or_answers_that_herald_cannot_read_is_said() {
    let sql = Herald(Lunarlights);
    assert_eq!(
        pollster::block_on(sql.transaction(vec![Statement::query("REFUSED", vec![])])),
        Err(SqlError::unavailable("statement 1: no such table: t"))
    );
    assert_eq!(
        pollster::block_on(sql.transaction(vec![Statement::query("BYTES", vec![])])),
        Err(SqlError::unavailable(Unbridged::Bytes))
    );
}
