use herald_lunarlight::answer_to_herald;
use herald_ports::{Changed, Sql, SqlError, Statement};
use lunarlight_store::Answer;

use crate::{NativePostgres, NativeSqlite};

/// Why a column herald does not read is refused.
pub(crate) const UNREAD_COLUMN: &str = "a column holds neither an integer nor text";

/// What each of `answers` changed and the rows it read, refused as a
/// column herald does not read where one holds what no herald value does.
pub(crate) fn answered(answers: Vec<Answer>) -> Result<Vec<Changed>, SqlError> {
    answers
        .into_iter()
        .map(|answer| answer_to_herald(answer).map_err(|_| SqlError::unavailable(UNREAD_COLUMN)))
        .collect()
}

/// A database the native binary keeps records in.
#[derive(Debug)]
pub enum NativeSql {
    /// A SQLite file.
    Sqlite(NativeSqlite),
    /// A Postgres database.
    Postgres(Box<NativePostgres>),
}

impl Sql for NativeSql {
    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Changed>, SqlError> {
        match self {
            Self::Sqlite(sql) => sql.transaction(statements).await,
            Self::Postgres(sql) => sql.transaction(statements).await,
        }
    }
}
