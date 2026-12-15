use std::path::Path;

use herald_ports::{BYTES, quoting, unbytes};
use jiff::SignedDuration;
use lunarlight_secret::Secret;
use lunarlight_store::{Answer, Dialect, Sql, Statement, StoreError};
use lunarlight_store_postgres::Postgres;
use lunarlight_store_sqlite::Sqlite;

use crate::postgres::{Timeouts, connected};

/// A database the native binary keeps records in (ADR-0005), kept by
/// Lunarlight's SQLite or Postgres store: an answer is refused where a row
/// holds bytes, which herald reads none of.
#[derive(Debug)]
pub enum NativeSql {
    /// A SQLite file, or a database in memory.
    Sqlite(Sqlite),
    /// A Postgres database.
    Postgres(Box<Postgres>),
}

impl NativeSql {
    /// The SQLite database in the file at `path`, made readable by its
    /// owner alone where it is new, whose transactions wait up to `busy`
    /// for another process to let go of it.
    ///
    /// # Errors
    ///
    /// When the file cannot be made or opened as a SQLite database.
    pub fn sqlite(path: &Path, busy: SignedDuration) -> Result<Self, StoreError> {
        Sqlite::open(path, busy.unsigned_abs()).map(Self::Sqlite)
    }

    /// A SQLite database in memory, gone when it is dropped.
    ///
    /// # Errors
    ///
    /// When SQLite cannot open one.
    pub fn in_memory() -> Result<Self, StoreError> {
        Sqlite::in_memory().map(Self::Sqlite)
    }

    /// The Postgres database the connection URL in `url` names, reached
    /// over TLS unless the URL sets `sslmode=disable`, within `timeouts`.
    /// Only `int4` and `int8` columns are read, as integers, and `text` and
    /// `varchar`, as text: a column of any other type is refused as its
    /// rows are read, so its transaction keeps nothing. An error quotes
    /// what the database said, as [`quoting`] does.
    ///
    /// # Errors
    ///
    /// When a timeout is longer than Postgres holds, the URL cannot be
    /// read, or the database cannot be reached.
    pub async fn postgres(url: &Secret<String>, timeouts: Timeouts) -> Result<Self, StoreError> {
        let postgres = connected(url, timeouts).await.map_err(quoting)?;
        Ok(Self::Postgres(Box::new(postgres)))
    }
}

impl Sql for NativeSql {
    fn dialect(&self) -> Dialect {
        match self {
            Self::Sqlite(sql) => sql.dialect(),
            Self::Postgres(sql) => sql.dialect(),
        }
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        let answers = match self {
            Self::Sqlite(sql) => sql.transaction(statements).await?,
            Self::Postgres(sql) => Box::pin(sql.transaction(statements))
                .await
                .map_err(quoting)?,
        };
        unbytes(answers, BYTES)
    }
}
