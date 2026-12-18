//! The databases Spin offers, through Lunarlight's Spin stores, and the
//! application variables it holds and the secrets its key-value store
//! keeps in pieces, through its own stable interfaces: Postgres, the
//! variables and the key-value store in every Spin build, SQLite in one
//! with the `spin` feature.

use herald_ports::{BYTES, unbytes};
#[cfg(feature = "spin")]
use jiff::SignedDuration;
use lunarlight_store::{Answer, Dialect, Sql, Statement, StoreError};
#[cfg(feature = "spin")]
use lunarlight_store_spin::SpinSqlite;
use lunarlight_store_spin::{Quoting, SpinPostgres, SpinPostgresSql};

use herald_pieces::{STORE, joined, spin_name};
use herald_spin::{key_value, variables};

/// A database Spin offers, kept by Lunarlight's Spin stores: an answer is
/// refused where a row holds bytes, which herald reads none of, and a
/// Postgres error quotes the database's message where it names no row's
/// data, as Lunarlight's `Quoting::Messages` words it.
#[derive(Debug)]
pub(super) enum SpinSql {
    #[cfg(feature = "spin")]
    Sqlite(lunarlight_store_spin::SpinSql<SpinSqlite>),
    Postgres(SpinPostgresSql<SpinPostgres>),
}

impl SpinSql {
    /// Spin's SQLite database `label`, whose transactions wait up to `busy`
    /// for another to let go of it.
    #[cfg(feature = "spin")]
    pub(super) fn sqlite(label: impl Into<String>, busy: SignedDuration) -> Self {
        let database = SpinSqlite::new(label);
        Self::Sqlite(lunarlight_store_spin::SpinSql::new(
            database,
            busy.unsigned_abs(),
        ))
    }

    /// The Postgres database `database`.
    pub(super) fn postgres(database: SpinPostgres) -> Self {
        Self::Postgres(SpinPostgresSql::new(database).quoting(Quoting::Messages))
    }
}

impl Sql for SpinSql {
    fn dialect(&self) -> Dialect {
        match self {
            #[cfg(feature = "spin")]
            Self::Sqlite(sql) => sql.dialect(),
            Self::Postgres(sql) => sql.dialect(),
        }
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        let answers = match self {
            #[cfg(feature = "spin")]
            Self::Sqlite(sql) => sql.transaction(statements).await?,
            Self::Postgres(sql) => sql.transaction(statements).await?,
        };
        unbytes(answers, BYTES)
    }
}

/// The Spin application variable herald's variable or secret `name` is
/// read from (ADR-0017): its value, `None` where the component is given no
/// variable by that name or the name is not one Spin takes, or why Spin
/// could not read it.
pub(super) fn variable(name: &str) -> Result<Option<String>, String> {
    match variables::get(&spin_name(name)) {
        Ok(value) => Ok(Some(value)),
        Err(variables::Error::InvalidName(_) | variables::Error::Undefined(_)) => Ok(None),
        Err(variables::Error::Provider(reason) | variables::Error::Other(reason)) => Err(reason),
    }
}

/// The secret `name` kept in pieces in Spin's key-value store `default`
/// (ADR-0017): `None` where the component may open no such store or no
/// first piece is kept, or why the store could not be read.
pub(super) fn pieces(name: &str) -> Result<Option<String>, String> {
    let store = match key_value::Store::open(STORE) {
        Ok(store) => store,
        Err(key_value::Error::NoSuchStore | key_value::Error::AccessDenied) => return Ok(None),
        Err(error) => return Err(format!("{error:?}")),
    };
    joined(name, |key| {
        store.get(key).map_err(|error| format!("{error:?}"))
    })
}
