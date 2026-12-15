use herald_ports::unbytes;
use lunarlight_store::{Answer, Dialect, Said, Sql, Statement, StoreError};

use crate::{NativePostgres, NativeSqlite};

/// Why a column herald does not read is refused.
pub(crate) const UNREAD_COLUMN: &str = "a column holds neither an integer nor text";

/// What each of `answers` changed and the rows it read, refused as a
/// column herald does not read where one holds what no herald value does.
pub(crate) fn answered(answers: Vec<Answer>) -> Result<Vec<Answer>, StoreError> {
    unbytes(answers, UNREAD_COLUMN)
}

/// `error`, refused as a column herald does not read where the store would
/// not read one, and as `reason` says otherwise, on the side it failed on.
pub(crate) fn reworded(
    error: &StoreError,
    reason: impl FnOnce(&StoreError) -> String,
) -> StoreError {
    if error.said().and_then(Said::column).is_some() {
        return error.clone().with_reason(UNREAD_COLUMN);
    }
    let reason = reason(error);
    error.clone().with_reason(reason)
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
    fn dialect(&self) -> Dialect {
        match self {
            Self::Sqlite(sql) => sql.dialect(),
            Self::Postgres(sql) => sql.dialect(),
        }
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        match self {
            Self::Sqlite(sql) => sql.transaction(statements).await,
            Self::Postgres(sql) => sql.transaction(statements).await,
        }
    }
}
