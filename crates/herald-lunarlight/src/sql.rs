//! A Lunarlight database as herald's.

use std::future::Future;

use herald_ports::{Changed, Sql, SqlError, Statement};

use crate::{Herald, answer_to_herald, statement_to_lunarlight};

/// `error` as herald's: a database that refused the statements, for the
/// store's reason.
#[must_use]
pub fn sql_error_to_herald(error: &lunarlight_store::StoreError) -> SqlError {
    SqlError::unavailable(error.reason())
}

impl<S: lunarlight_store::Sql> Sql for Herald<S> {
    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Changed>, SqlError>> + Send {
        let bridged: Vec<_> = statements
            .into_iter()
            .map(statement_to_lunarlight)
            .collect();
        let answered = self.0.transaction(bridged);
        async move {
            let answers = answered
                .await
                .map_err(|error| sql_error_to_herald(&error))?;
            answers
                .into_iter()
                .map(|answer| answer_to_herald(answer).map_err(SqlError::unavailable))
                .collect()
        }
    }
}

#[cfg(test)]
mod tests;
