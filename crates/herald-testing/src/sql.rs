use std::collections::VecDeque;
use std::sync::Mutex;

use lunarlight_store::{Answer, Dialect, Sql, Statement, StoreError};

use crate::lock;

/// A database that answers each transaction with the next scripted answer,
/// and keeps every transaction it was sent. It speaks SQLite unless it is
/// told otherwise.
#[derive(Debug)]
pub struct ScriptedSql {
    dialect: Dialect,
    answers: Mutex<VecDeque<Result<Vec<Answer>, StoreError>>>,
    sent: Mutex<Vec<Vec<Statement>>>,
}

impl Default for ScriptedSql {
    fn default() -> Self {
        Self::speaking(Dialect::Sqlite)
    }
}

impl ScriptedSql {
    /// The database speaking `dialect`, with no answer queued.
    #[must_use]
    pub fn speaking(dialect: Dialect) -> Self {
        Self {
            dialect,
            answers: Mutex::default(),
            sent: Mutex::default(),
        }
    }

    /// The database with `answer` queued for the next transaction.
    #[must_use]
    pub fn answering(self, answer: Result<Vec<Answer>, StoreError>) -> Self {
        lock(&self.answers).push_back(answer);
        self
    }

    /// Every transaction sent, in order.
    #[must_use]
    pub fn sent(&self) -> Vec<Vec<Statement>> {
        lock(&self.sent).clone()
    }
}

impl Sql for ScriptedSql {
    fn dialect(&self) -> Dialect {
        self.dialect
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        lock(&self.sent).push(statements);
        lock(&self.answers)
            .pop_front()
            .unwrap_or_else(|| Err(StoreError::unavailable("no answer was scripted")))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::Value;

    use super::*;

    #[test]
    fn each_transaction_gets_the_next_answer_and_is_kept() {
        let sql = ScriptedSql::default().answering(Ok(vec![Answer {
            rows: vec![vec![Value::Integer(1)]],
            changed: 0,
        }]));
        let statement = Statement::query("SELECT 1", vec![]);
        let answer = pollster::block_on(sql.transaction(vec![statement.clone()])).unwrap();
        assert_eq!(answer[0].rows, [[Value::Integer(1)]]);
        assert!(pollster::block_on(sql.transaction(vec![])).is_err());
        assert_eq!(sql.sent(), [vec![statement], vec![]]);
        assert_eq!(sql.dialect(), Dialect::Sqlite);
        assert_eq!(
            ScriptedSql::speaking(Dialect::Postgres).dialect(),
            Dialect::Postgres
        );
    }
}
