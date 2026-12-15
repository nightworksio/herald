//! The databases Spin offers, through Lunarlight's Spin stores, and the
//! models it runs, the application variables it holds and the secrets its
//! key-value store keeps in pieces, through its own stable interfaces:
//! Postgres, the variables and the key-value store in every Spin build,
//! SQLite and the models in one with the `spin` feature.

#[cfg(feature = "spin")]
use std::future::{Future, ready};

use herald_ports::{BYTES, unbytes};
#[cfg(feature = "spin")]
use herald_ports::{Infer, InferError, Inference};
#[cfg(feature = "spin")]
use jiff::SignedDuration;
use lunarlight_secret::Secret;
use lunarlight_store::{Answer, Dialect, Sql, Statement, StoreError};
#[cfg(feature = "spin")]
use lunarlight_store_spin::SpinSqlite;
use lunarlight_store_spin::{Quoting, SpinPostgres, SpinPostgresSql};

use herald_pieces::{STORE, joined, spin_name};
#[cfg(feature = "spin")]
use herald_spin::llm;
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

    /// The Postgres database at `address`, reached over TLS unless it sets
    /// `sslmode=disable`.
    pub(super) fn postgres(address: &Secret<String>) -> Self {
        Self::Postgres(SpinPostgresSql::new(SpinPostgres::new(address)).quoting(Quoting::Messages))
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

/// What Spin's `llm` interface is asked with but the most tokens: Spin's
/// own defaults.
#[cfg(feature = "spin")]
const PARAMS: llm::InferencingParams = llm::InferencingParams {
    max_tokens: 100,
    repeat_penalty: 1.1,
    repeat_penalty_last_n_token_count: 64,
    temperature: 0.8,
    top_k: 40,
    top_p: 0.9,
};

/// The models Spin runs beside herald, through its `llm` interface
/// (ADR-0059).
#[cfg(feature = "spin")]
#[derive(Debug)]
pub(super) struct SpinLlm;

#[cfg(feature = "spin")]
impl Infer for SpinLlm {
    fn infer(
        &self,
        inference: Inference,
    ) -> impl Future<Output = Result<Vec<u8>, InferError>> + Send {
        let prompt = String::from_utf8_lossy(&inference.inputs);
        let params = llm::InferencingParams {
            max_tokens: inference.tokens,
            ..PARAMS
        };
        ready(match llm::infer(&inference.model, &prompt, Some(params)) {
            Ok(inferred) if inferred.text.len() > inference.most => Err(InferError::TooLarge {
                most: inference.most,
            }),
            Ok(inferred) => Ok(inferred.text.into_bytes()),
            Err(error) => Err(InferError::failed(format!("{error:?}"))),
        })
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
