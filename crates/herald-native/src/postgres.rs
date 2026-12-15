use std::error::Error as _;

use herald_core::Duration;
use jiff::SignedDuration;
use lunarlight_secret::Secret;
use lunarlight_store::{Answer, Closing, Dialect, FailedKind, Said, Sql, Statement, StoreError};
use lunarlight_store_postgres::{Columns, Options, Postgres, Timeout};

use crate::http::chain;
use crate::sql::{answered, reworded};

/// A Postgres database, through which the `postgres` store keeps its records
/// (ADR-0005), kept by Lunarlight's Postgres store. The connection is TLS
/// unless its URL sets `sslmode=disable`: `prefer`, which falls back to plain
/// text unasked, is held to `require`. Each transaction runs on the one
/// connection, one after the other, and a connection the database closed is
/// made again before the next one. Only `int4` and `int8` columns are read,
/// as integers, and `text` and `varchar`, as text: a column of any other
/// type is refused as its rows are read, so its transaction keeps nothing.
pub struct NativePostgres {
    postgres: Postgres,
}

impl std::fmt::Debug for NativePostgres {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NativePostgres")
            .finish_non_exhaustive()
    }
}

/// How long making a connection, running one statement and waiting for any
/// answer may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// Making a connection.
    pub connect: SignedDuration,
    /// One statement, after which the database cancels it.
    pub statement: SignedDuration,
    /// Any answer of the database, after which the connection is given up
    /// as closed with nothing said, and made again before the next
    /// transaction.
    pub answer: SignedDuration,
}

/// Why a connection closed, as herald says it: the database's error as the
/// driver writes it, `db error: ` and its severity before its message and
/// its detail and hint after; or what was said, where the database said
/// nothing.
fn closing(said: &Said) -> String {
    let message = said.message().expose();
    let Some(severity) = said.severity() else {
        return message.clone();
    };
    let detail = said
        .detail()
        .map(|detail| format!("\nDETAIL: {}", detail.expose()))
        .unwrap_or_default();
    let hint = said
        .hint()
        .map(|hint| format!("\nHINT: {}", hint.expose()))
        .unwrap_or_default();
    format!("db error: {severity}: {message}{detail}{hint}")
}

/// What `error` says, as herald says it: the driver's error and each of
/// its causes, where the driver failed; what the database said, where it
/// said something; and the store's own reason otherwise.
fn told(error: &StoreError) -> String {
    match (error.source(), error.said()) {
        (Some(source), _) => chain(source),
        (None, Some(said)) => said.message().expose().clone(),
        (None, None) => error.reason().to_owned(),
    }
}

/// How long the database said nothing before its connection was given up,
/// as herald writes a length of time.
fn silent(waited: std::time::Duration) -> String {
    let waited = SignedDuration::try_from(waited).unwrap_or(SignedDuration::MAX);
    format!(
        "the database said nothing for {}",
        Duration(waited).written()
    )
}

/// Why `error` came, as herald words it: a connection made again in vain,
/// which the driver or the database told of, with why the one before
/// closed, what the database said or for how long it said nothing; and
/// what was said otherwise, which for a question left unanswered is that
/// it was.
fn reason(error: &StoreError) -> String {
    let told = told(error);
    let remade = error.source().is_some() || error.said().is_some();
    let closed = match error.closing() {
        Some(Closing::Said(said)) if remade => closing(said),
        Some(Closing::Silent { waited }) if remade => silent(*waited),
        _ => return told,
    };
    format!("the connection closed ({closed}) and could not be made again: {told}")
}

/// `error` as herald words it: a column herald does not read where the
/// store would not read one, and as [`reason`] says otherwise.
fn worded(error: &StoreError) -> StoreError {
    reworded(error, reason)
}

/// `timeout`, the `key` timeout, as Lunarlight's Postgres store holds one.
///
/// # Errors
///
/// Where it is no time, or longer than Postgres holds.
fn timed(key: &str, timeout: SignedDuration) -> Result<Timeout, StoreError> {
    Timeout::new(timeout.unsigned_abs()).map_err(|refused| {
        StoreError::unavailable(format_args!(
            "the {key} timeout of {} is refused: {refused}",
            Duration(timeout).written()
        ))
    })
}

impl NativePostgres {
    /// The database the connection URL in `url` names, reached over TLS
    /// unless the URL sets `sslmode=disable`, within `timeouts`, reading
    /// columns as [`NativePostgres`] says.
    ///
    /// # Errors
    ///
    /// When the URL cannot be read, or the database cannot be reached.
    pub async fn connect(url: &Secret<String>, timeouts: Timeouts) -> Result<Self, StoreError> {
        let options = Options {
            connect: timed("connect", timeouts.connect)?,
            statement: timed("statement", timeouts.statement)?,
            answer: Some(timed("answer", timeouts.answer)?),
            columns: Columns::IntegersAndText,
            ..Options::default()
        };
        let postgres =
            Box::pin(Postgres::connect(url, &options))
                .await
                .map_err(|error| match error.failed() {
                    FailedKind::Unaddressed => error.clone().with_reason(format_args!(
                        "the secret {} is not a Postgres connection URL",
                        url.name().unwrap_or_default()
                    )),
                    _ => worded(&error),
                })?;
        Ok(Self { postgres })
    }
}

impl Sql for NativePostgres {
    fn dialect(&self) -> Dialect {
        self.postgres.dialect()
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        let answers = Box::pin(self.postgres.transaction(statements))
            .await
            .map_err(|error| worded(&error))?;
        answered(answers)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::{Column, Unreadable};

    use super::*;

    #[test]
    fn why_a_connection_closed_reads_as_the_driver_wrote_the_database_s_error() {
        let fatal =
            Said::new("terminating connection due to administrator command").with_severity("FATAL");
        assert_eq!(
            closing(&fatal),
            "db error: FATAL: terminating connection due to administrator command"
        );
        assert_eq!(
            closing(&fatal.with_detail("the server is shutting down")),
            "db error: FATAL: terminating connection due to administrator command\nDETAIL: the server is shutting down"
        );
        assert_eq!(
            closing(&Said::new("connection closed")),
            "connection closed"
        );
    }

    #[test]
    fn why_a_connection_closed_shows_the_database_s_hint_after_its_detail() {
        let fatal = Said::new("too many connections for role \"herald\"")
            .with_severity("FATAL")
            .with_hint("Raise the role's connection limit.");
        assert_eq!(
            closing(&fatal),
            "db error: FATAL: too many connections for role \"herald\"\nHINT: Raise the role's connection limit."
        );
        assert_eq!(
            closing(&fatal.with_detail("the limit is 2")),
            "db error: FATAL: too many connections for role \"herald\"\nDETAIL: the limit is 2\nHINT: Raise the role's connection limit."
        );
    }

    #[test]
    fn a_timeout_is_held_to_what_postgres_holds_as_the_config_holds_it() {
        let most = herald_store_postgres::MOST_TIMEOUT;
        assert_eq!(most.unsigned_abs(), Timeout::MOST);
        assert_eq!(
            timed("statement", most).map(Timeout::get),
            Ok(Timeout::MOST)
        );
        assert_eq!(
            timed(
                "answer",
                most.saturating_add(SignedDuration::from_millis(1))
            )
            .err(),
            Some(StoreError::unavailable(
                "the answer timeout of 2147483648ms is refused: a timeout is more than no time and at most 2147483647 ms"
            ))
        );
        assert!(timed("connect", SignedDuration::ZERO).is_err());
    }

    #[tokio::test]
    async fn a_url_the_store_cannot_read_is_named_by_its_secret_alone() {
        let timeouts = Timeouts {
            connect: SignedDuration::from_secs(1),
            statement: SignedDuration::from_secs(1),
            answer: SignedDuration::from_secs(2),
        };
        let unread = NativePostgres::connect(
            &Secret::named("DATABASE_URL", "postgres://herald:pw@db:notaport/herald"),
            timeouts,
        )
        .await;
        assert_eq!(
            unread.err().map(|error| error.to_string()),
            Some(
                "the store's address could not be read: the secret DATABASE_URL is not a Postgres connection URL"
                    .to_owned()
            )
        );
    }

    #[tokio::test]
    async fn a_database_that_never_answers_is_given_up_on_at_the_connect_timeout() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let timeouts = Timeouts {
            connect: SignedDuration::from_millis(300),
            statement: SignedDuration::from_secs(1),
            answer: SignedDuration::from_secs(2),
        };
        let unanswered = NativePostgres::connect(
            &Secret::named(
                "DATABASE_URL",
                format!("postgres://herald@127.0.0.1:{port}/herald?sslmode=disable"),
            ),
            timeouts,
        )
        .await;
        assert_eq!(
            unanswered.err().map(|error| error.to_string()),
            Some(
                "the store could not be reached: the database did not answer within 300 ms"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_store_error_is_worded_from_what_was_said_of_it() {
        let column = Column {
            index: 0,
            name: "float8".to_owned(),
            held: Unreadable::Type("float8".to_owned()),
        };
        assert_eq!(
            worded(
                &StoreError::refused("statement 1: a column is of the type float8")
                    .with_said(Said::new("a column is of the type float8").with_column(column))
            )
            .to_string(),
            "the store refused: a column holds neither an integer nor text"
        );
        assert_eq!(
            worded(&StoreError::unavailable(
                "the database did not answer within 5 ms"
            ))
            .to_string(),
            "the store could not be reached: the database did not answer within 5 ms"
        );
        let source = std::io::Error::other("the socket broke");
        assert_eq!(
            worded(&StoreError::unavailable("error connecting").with_source(source)).to_string(),
            "the store could not be reached: the socket broke"
        );
        let refused = StoreError::unavailable("error 28000")
            .with_said(Said::new("role \"x\" is not permitted to log in").with_severity("FATAL"))
            .with_closing(Said::new("connection closed"));
        assert_eq!(
            worded(&refused).to_string(),
            "the store could not be reached: the connection closed (connection closed) and could not be made again: role \"x\" is not permitted to log in"
        );
    }

    #[test]
    fn a_connection_given_up_on_as_silent_says_for_how_long_the_database_said_nothing() {
        let unmade = |closing: Closing| {
            worded(
                &StoreError::unavailable("error connecting")
                    .with_source(std::io::Error::other("the socket broke"))
                    .with_closing(closing),
            )
            .to_string()
        };
        assert_eq!(
            unmade(Closing::Silent {
                waited: std::time::Duration::from_secs(300)
            }),
            "the store could not be reached: the connection closed (the database said nothing for 5m) and could not be made again: the socket broke"
        );
        assert_eq!(
            unmade(Closing::Silent {
                waited: std::time::Duration::from_millis(1500)
            }),
            "the store could not be reached: the connection closed (the database said nothing for 1500ms) and could not be made again: the socket broke"
        );
    }

    #[test]
    fn a_question_left_unanswered_says_so_though_its_connection_closed_silent() {
        let unanswered = StoreError::unavailable("the database did not answer within 300 ms")
            .with_closing(Closing::Silent {
                waited: std::time::Duration::from_millis(300),
            });
        assert_eq!(
            worded(&unanswered).to_string(),
            "the store could not be reached: the database did not answer within 300 ms"
        );
        let said = StoreError::unavailable("the database did not answer within 300 ms")
            .with_closing(Said::new(
                "terminating connection due to administrator command",
            ));
        assert_eq!(
            worded(&said).to_string(),
            "the store could not be reached: the database did not answer within 300 ms"
        );
    }
}
