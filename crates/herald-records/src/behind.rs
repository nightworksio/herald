//! A database a herald server keeps records in, reached from elsewhere at
//! its store endpoint (ADR-0119): each transaction one request, run there
//! in one transaction of the server's own database, and only the
//! statements herald keeps its records with taken.

use std::fmt;

use herald_core::{media, status};
use herald_ports::{
    Answered as _, Answering as _, Answers, Asking as _, Changed, DynSql, Sql, SqlError, Statement,
    Value,
};
use lunarlight_http::{Http, Method};
use lunarlight_secret::{Secret, SecretText};
use serde::{Deserialize, Serialize};

use crate::sql::Dialect;

/// Where a herald server serves the database of the store it keeps, under
/// `[server] base`.
pub const STORE: &str = "/store";

/// How many characters of a refusal's body an error shows.
const SHOWN: usize = 200;

/// What to do where the endpoint refuses the token.
const UNTOKENED: &str = "present a token whose SHA-256 [store] tokens holds";

/// What to do where nothing is served at the endpoint.
const UNFRONTED: &str = "the Worker serves its store there where its [store] tokens hold a token and [server] url is its address";

/// One transaction, as a request's body carries it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transaction {
    statements: Vec<Wired>,
}

/// One statement, as a request's body carries it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wired {
    sql: String,
    params: Vec<Param>,
    answers: Answering,
}

/// What a statement answers with, as a request's body names it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Answering {
    Rows,
    Changes,
}

/// A value, as JSON carries it: a number, a string or `null`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum Param {
    Integer(i64),
    Text(String),
    Null(()),
}

/// What each statement of a transaction answered, as a response's body
/// carries it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answered {
    answers: Vec<Answer>,
}

/// What one statement answered, as a response's body carries it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    rows: Vec<Vec<Param>>,
    changed: u64,
}

impl From<Value> for Param {
    fn from(value: Value) -> Self {
        match value {
            Value::Null => Self::Null(()),
            Value::Integer(integer) => Self::Integer(integer),
            Value::Text(text) => Self::Text(text),
        }
    }
}

impl From<Param> for Value {
    fn from(param: Param) -> Self {
        match param {
            Param::Null(()) => Self::Null,
            Param::Integer(integer) => Self::Integer(integer),
            Param::Text(text) => Self::Text(text),
        }
    }
}

impl From<Statement> for Wired {
    fn from(statement: Statement) -> Self {
        Self {
            sql: statement.sql,
            params: statement.params.into_iter().map(Param::from).collect(),
            answers: match statement.answers {
                Answers::Rows => Answering::Rows,
                Answers::Changes => Answering::Changes,
            },
        }
    }
}

impl From<Wired> for Statement {
    fn from(wired: Wired) -> Self {
        Self {
            sql: wired.sql,
            params: wired.params.into_iter().map(Value::from).collect(),
            answers: match wired.answers {
                Answering::Rows => Answers::Rows,
                Answering::Changes => Answers::Changes,
            },
        }
    }
}

impl From<Changed> for Answer {
    fn from(changed: Changed) -> Self {
        Self {
            rows: changed
                .rows
                .into_iter()
                .map(|row| row.into_iter().map(Param::from).collect())
                .collect(),
            changed: changed.changed,
        }
    }
}

impl From<Answer> for Changed {
    fn from(answer: Answer) -> Self {
        Self {
            rows: answer
                .rows
                .into_iter()
                .map(|row| row.into_iter().map(Value::from).collect())
                .collect(),
            changed: answer.changed,
        }
    }
}

/// Why a store endpoint ran no transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unserved {
    /// The body is not a transaction.
    Unread(String),
    /// A statement is not one herald keeps its records with.
    Foreign,
    /// The database refused the transaction.
    Refused(SqlError),
}

impl Unserved {
    /// The status a store endpoint answers it with.
    #[must_use]
    pub const fn status(&self) -> u16 {
        match self {
            Self::Unread(_) => status::BAD_REQUEST,
            Self::Foreign => status::UNPROCESSABLE,
            Self::Refused(_) => status::UNAVAILABLE,
        }
    }
}

impl fmt::Display for Unserved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread(why) => write!(f, "the body is not a transaction: {why}"),
            Self::Foreign => f.write_str("a statement is not one herald keeps its records with"),
            Self::Refused(error) => error.fmt(f),
        }
    }
}

/// The database of the store a herald server keeps, which it serves at
/// [`STORE`] (ADR-0119).
#[derive(Clone, Copy)]
pub struct Served<'a> {
    /// The database.
    pub sql: &'a dyn DynSql,
    /// The SQL it speaks.
    pub dialect: Dialect,
}

impl fmt::Debug for Served<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Served")
            .field("dialect", &self.dialect)
            .finish_non_exhaustive()
    }
}

impl Served<'_> {
    /// The body answering the transaction `body` carries, run in one
    /// transaction of the database where each of its statements is one
    /// [`SqlRecords`](crate::SqlRecords) runs.
    ///
    /// # Errors
    ///
    /// Where the body is not a transaction, a statement is not herald's, or
    /// the database refuses the transaction.
    pub async fn answer(&self, body: &[u8]) -> Result<Vec<u8>, Unserved> {
        let asked: Transaction =
            serde_json::from_slice(body).map_err(|error| Unserved::Unread(error.to_string()))?;
        let kept = self.dialect.statements();
        if asked
            .statements
            .iter()
            .any(|statement| !kept.contains(&statement.sql))
        {
            return Err(Unserved::Foreign);
        }
        let statements = asked.statements.into_iter().map(Statement::from).collect();
        let answers = self
            .sql
            .transaction_boxed(statements)
            .await
            .map_err(Unserved::Refused)?;
        let answered = Answered {
            answers: answers.into_iter().map(Answer::from).collect(),
        };
        serde_json::to_vec(&answered)
            .map_err(SqlError::unavailable)
            .map_err(Unserved::Refused)
    }
}

/// A database a herald server keeps, reached at its store endpoint with a
/// token `[store] tokens` holds (ADR-0119).
pub struct Behind<H> {
    http: H,
    url: String,
    token: Secret<String>,
}

impl<H> fmt::Debug for Behind<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Behind")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

impl<H> Behind<H> {
    /// The database served at `url`, reached through `http` with `token`.
    #[must_use]
    pub fn new(http: H, url: impl Into<String>, token: Secret<String>) -> Self {
        Self {
            http,
            url: url.into(),
            token,
        }
    }

    fn unavailable(&self, why: impl fmt::Display) -> SqlError {
        SqlError::unavailable(format!("the store endpoint {} {why}", self.url))
    }
}

impl<H: Http> Sql for Behind<H> {
    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Changed>, SqlError> {
        let count = statements.len();
        let asked = Transaction {
            statements: statements.into_iter().map(Wired::from).collect(),
        };
        let body = serde_json::to_vec(&asked).map_err(SqlError::unavailable)?;
        let request = herald_ports::request(Method::Post, SecretText::plain(&self.url))
            .bearing(self.token.clone())
            .header("Content-Type", SecretText::plain(media::JSON))
            .accepting(media::JSON)
            .sealed_body(body);
        let response = self
            .http
            .answer(request)
            .await
            .map_err(|error| self.unavailable(format_args!("could not be reached: {error}")))?;
        if response.status != status::OK {
            let said: String = String::from_utf8_lossy(response.whole())
                .chars()
                .take(SHOWN)
                .collect();
            let said = match said.trim() {
                "" => String::new(),
                said => format!(": {said}"),
            };
            let remedy = match response.status {
                status::UNAUTHORIZED => format!("; {UNTOKENED}"),
                status::NOT_FOUND => format!("; {UNFRONTED}"),
                _ => String::new(),
            };
            return Err(
                self.unavailable(format_args!("answered {}{said}{remedy}", response.status))
            );
        }
        let answered: Answered = serde_json::from_slice(response.whole())
            .map_err(|error| self.unavailable(format_args!("answered no transaction: {error}")))?;
        if answered.answers.len() != count {
            return Err(self.unavailable(format_args!(
                "answered {} statements of {count}",
                answered.answers.len()
            )));
        }
        Ok(answered.answers.into_iter().map(Changed::from).collect())
    }
}

#[cfg(test)]
mod tests;
