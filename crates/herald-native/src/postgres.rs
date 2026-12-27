use herald_core::Duration;
use jiff::SignedDuration;
use lunarlight_secret::Secret;
use lunarlight_store::StoreError;
use lunarlight_store_postgres::{Columns, Options, Postgres, Quoting, Timeout};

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

/// The database the connection URL in `url` names, within `timeouts`,
/// reading integers and text alone.
///
/// # Errors
///
/// When a timeout is longer than Postgres holds, the URL cannot be read, or
/// the database cannot be reached.
pub(crate) async fn connected(
    url: &Secret<String>,
    timeouts: Timeouts,
) -> Result<Postgres, StoreError> {
    let options = Options {
        connect: timed("connect", timeouts.connect)?,
        statement: timed("statement", timeouts.statement)?,
        answer: Some(timed("answer", timeouts.answer)?),
        columns: Columns::IntegersAndText,
        quoting: Quoting::Messages,
        ..Options::default()
    };
    Box::pin(Postgres::connect(url, &options)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_is_held_to_what_postgres_holds_as_the_config_holds_it() {
        let most = lunarlight_store_postgres_dialect::MOST_TIMEOUT_SIGNED;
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
        let unread = connected(
            &Secret::named("DATABASE_URL", "postgres://herald:pw@db:notaport/herald"),
            timeouts,
        )
        .await;
        assert_eq!(
            unread.err().map(|error| error.to_string()),
            Some(
                "the store's address could not be read: [REDACTED:DATABASE_URL] is not the address of a database"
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
        let unanswered = connected(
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
}
