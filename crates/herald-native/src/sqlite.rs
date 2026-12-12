use std::fs::OpenOptions;
use std::future::Future;
use std::io::ErrorKind;
use std::path::Path;

use herald_lunarlight::{answer_to_herald, statement_to_lunarlight};
use herald_ports::{Changed, Sql, SqlError, Statement};
use jiff::SignedDuration;
use lunarlight_store::{Said, Sql as _, StoreError};
use lunarlight_store_sqlite::Sqlite;

/// Why a column herald does not read is refused.
const UNREAD_COLUMN: &str = "a column holds neither an integer nor text";

/// A SQLite database in one file, or in memory, through which the `sqlite`
/// store keeps its records (ADR-0005), kept by Lunarlight's SQLite store.
/// Each transaction takes the write lock as it begins, so two processes on
/// one file run theirs one after the other, and runs on a blocking thread,
/// so waiting for the lock holds up no other work.
#[derive(Debug)]
pub struct NativeSqlite {
    sqlite: Sqlite,
}

/// Makes the file at `path`, readable and writable by its owner alone,
/// where there is none.
fn made(path: &Path) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(path) {
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        opened => opened.map(drop),
    }
}

/// What SQLite said, as herald says it: its message, and where it could not
/// read a statement, the statement and where in it.
fn said(said: &Said) -> String {
    let message = said.message().expose();
    match said.statement().zip(said.offset()) {
        Some((sql, offset)) => format!("{message} in {sql} at offset {offset}"),
        None => message.clone(),
    }
}

/// `error` as herald's: a column herald does not read where the store
/// would not read one, what SQLite said where it said something else, and
/// the store's own reason otherwise.
fn worded(error: &StoreError) -> SqlError {
    let told = error.said();
    if told.is_some_and(|told| told.column().is_some()) {
        return SqlError::unavailable(UNREAD_COLUMN);
    }
    SqlError::unavailable(told.map_or_else(|| error.reason().to_owned(), said))
}

impl NativeSqlite {
    /// The database in the file at `path`, made readable by its owner alone
    /// where it is new, whose transactions wait up to `busy` for another
    /// process to let go of it.
    ///
    /// # Errors
    ///
    /// When the file cannot be made or opened as a SQLite database.
    pub fn open(path: &Path, busy: SignedDuration) -> Result<Self, SqlError> {
        made(path).map_err(|error| {
            SqlError::unavailable(format_args!(
                "{} could not be made: {error}",
                path.display()
            ))
        })?;
        Self::kept(Sqlite::open(path, busy.unsigned_abs()))
    }

    /// A database in memory, gone when it is dropped.
    ///
    /// # Errors
    ///
    /// When SQLite cannot open one.
    pub fn in_memory() -> Result<Self, SqlError> {
        Self::kept(Sqlite::in_memory())
    }

    fn kept(opened: Result<Sqlite, StoreError>) -> Result<Self, SqlError> {
        opened
            .map(|sqlite| Self { sqlite })
            .map_err(|error| worded(&error))
    }
}

impl Sql for NativeSqlite {
    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Changed>, SqlError>> + Send {
        let bridged: Vec<_> = statements
            .into_iter()
            .map(statement_to_lunarlight)
            .collect();
        async move {
            let answers = self
                .sqlite
                .transaction(bridged)
                .await
                .map_err(|error| worded(&error))?;
            answers
                .into_iter()
                .map(|answer| {
                    answer_to_herald(answer).map_err(|_| SqlError::unavailable(UNREAD_COLUMN))
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::{Column, Unreadable};

    use super::*;

    #[test]
    fn what_sqlite_said_reads_as_rusqlite_wrote_it() {
        assert_eq!(said(&Said::new("database is locked")), "database is locked");
        let unread = Said::new("near \"NOT\": syntax error").with_statement("NOT SQL", Some(0));
        assert_eq!(
            said(&unread),
            "near \"NOT\": syntax error in NOT SQL at offset 0"
        );
        let nowhere = Said::new("incomplete input").with_statement("SELECT", None);
        assert_eq!(said(&nowhere), "incomplete input");
    }

    #[test]
    fn a_column_the_store_would_not_read_is_one_herald_does_not_read_and_else_the_store_s_reason() {
        let column = Column {
            index: 0,
            name: "1.5".to_owned(),
            held: Unreadable::Fraction,
        };
        assert_eq!(
            worded(
                &StoreError::refused("statement 1: a column holds a fraction")
                    .with_said(Said::new("a column holds a fraction").with_column(column))
            ),
            SqlError::unavailable(UNREAD_COLUMN)
        );
        assert_eq!(
            worded(&StoreError::unavailable("the task stopped")),
            SqlError::unavailable("the task stopped")
        );
        assert_eq!(
            worded(
                &StoreError::refused("statement 1 could not be read").with_said(
                    Said::new("near \"NOT\": syntax error").with_statement("NOT SQL", Some(0))
                )
            ),
            SqlError::unavailable("near \"NOT\": syntax error in NOT SQL at offset 0")
        );
    }
}
