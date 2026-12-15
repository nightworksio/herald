use lunarlight_store::{Answer, FailedKind, Said, StoreError, Value, postgres};

/// Why a value of bytes is refused: herald binds and reads integers, text
/// and `NULL` alone.
pub const BYTES: &str = "a value is bytes, which herald binds and reads none of";

/// `answers`, refused for `why` where a row holds bytes, which herald reads
/// none of.
///
/// # Errors
///
/// Where a row holds bytes.
pub fn unbytes(answers: Vec<Answer>, why: &str) -> Result<Vec<Answer>, StoreError> {
    let bytes = answers
        .iter()
        .flat_map(|answer| &answer.rows)
        .flatten()
        .any(|value| matches!(value, Value::Bytes(_)));
    if bytes {
        return Err(StoreError::refused(why));
    }
    Ok(answers)
}

/// The classes of SQLSTATE whose messages name a role, a database or the
/// state of the server, and never what a row or a statement held: a
/// connection, authorization, too few resources and an operator's doing.
const QUOTED_CLASSES: [&str; 4] = ["08", "28", "53", "57"];

/// The SQLSTATE of a database that does not exist, whose message names it.
const NO_SUCH_DATABASE: &str = "3D000";

/// Whether the message of an error of `sqlstate` is quoted: where its
/// class is one of [`QUOTED_CLASSES`], or it is [`NO_SUCH_DATABASE`]. The
/// message of any other may quote what a row or a statement held.
fn quoted(sqlstate: &str) -> bool {
    sqlstate == NO_SUCH_DATABASE
        || QUOTED_CLASSES
            .iter()
            .any(|class| sqlstate.starts_with(class))
}

/// `error`, its reason quoting what the database said where it names a
/// SQLSTATE whose message names no row's data, as [`quoted`] says: the
/// error's message with the error's code beside it, and the message the
/// connection closed with beside that closing's code. Any other code is
/// named alone. The detail and the hint, where a database quotes what a
/// statement held, are left out, and the reason withholds what reads as a
/// credential, as every store error's does.
#[must_use]
pub fn quoting(error: StoreError) -> StoreError {
    let mut reason = error.reason().to_owned();
    if let Some((named, message)) = error.closed().and_then(spoken) {
        reason = reason.replacen(&format!("({named})"), &format!("({message}, {named})"), 1);
    }
    if let Some((named, message)) = error.said().and_then(spoken)
        && let Some(before) = reason.strip_suffix(&named)
    {
        reason = format!("{before}{message} ({named})");
    }
    error.with_reason(reason)
}

/// The words a store tells what the database said by, and the database's
/// message, where the database gave a SQLSTATE whose message is quoted.
fn spoken(said: &Said) -> Option<(String, &str)> {
    let sqlstate = said.sqlstate().filter(|sqlstate| quoted(sqlstate))?;
    let named = postgres::named(sqlstate, said.constraint());
    Some((named, said.message().expose()))
}

/// A key-value store or a database that did not do what it was asked, as
/// a store that could not be reached: for its reason where it could not be
/// reached, and for all it said where it failed otherwise.
impl From<StoreError> for crate::StoreError {
    fn from(error: StoreError) -> Self {
        match error.failed() {
            FailedKind::Unavailable => Self::unavailable(error.reason()),
            _ => Self::unavailable(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_store::Closing;

    use super::*;

    #[test]
    fn answers_holding_no_bytes_are_kept_and_any_holding_some_are_refused() {
        let kept = vec![
            Answer::changed(2),
            Answer::rows(vec![vec![
                Value::Null,
                Value::Integer(1),
                Value::Text("t".to_owned()),
            ]]),
        ];
        assert_eq!(unbytes(kept.clone(), BYTES), Ok(kept));
        let bytes = vec![Answer::rows(vec![
            vec![Value::Null],
            vec![Value::Bytes(b"b".to_vec())],
        ])];
        assert_eq!(
            unbytes(bytes, BYTES).map_err(|error| error.to_string()),
            Err(
                "the store refused: a value is bytes, which herald binds and reads none of"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_message_is_quoted_for_a_connection_a_login_resources_an_operator_or_a_database_alone() {
        for sqlstate in ["08006", "28000", "3D000", "53300", "57P01", "57014"] {
            assert!(quoted(sqlstate), "{sqlstate}");
        }
        for sqlstate in [
            "22P02", "22001", "23502", "23505", "3D001", "42601", "0", "",
        ] {
            assert!(!quoted(sqlstate), "{sqlstate}");
        }
    }

    #[test]
    fn a_database_s_message_is_quoted_beside_each_sqlstate_a_reason_names() {
        let missing = StoreError::refused("error 3D000").with_said(
            Said::new("database \"herald\" does not exist")
                .with_sqlstate("3D000")
                .with_detail("It was dropped.")
                .with_hint("Make it."),
        );
        let quoted = quoting(missing.clone());
        assert_eq!(
            quoted.to_string(),
            "the store refused: database \"herald\" does not exist (error 3D000)"
        );
        assert_eq!(quoted.said(), missing.said());
        let remade = StoreError::refused(
            "the connection ended (error 57P01) and could not be made again: error 28000",
        )
        .with_said(
            Said::new("role \"x\" is not permitted to log in")
                .with_severity("FATAL")
                .with_sqlstate("28000"),
        )
        .with_closing(
            Said::new("terminating connection due to administrator command")
                .with_severity("FATAL")
                .with_sqlstate("57P01"),
        );
        let quoted = quoting(remade.clone());
        assert_eq!(
            quoted.to_string(),
            "the store refused: the connection ended (terminating connection due to administrator command, error 57P01) and could not be made again: role \"x\" is not permitted to log in (error 28000)"
        );
        assert_eq!(quoted.closing(), remade.closing());
    }

    #[test]
    fn the_message_of_a_code_that_may_quote_a_row_is_not_quoted() {
        let unread = StoreError::refused("statement 2: error 22P02").with_said(
            Said::new("invalid input syntax for type integer: \"ada@example.com\"")
                .with_sqlstate("22P02"),
        );
        assert_eq!(quoting(unread.clone()), unread);
        let duplicate = StoreError::refused("statement 2: error 23505 of the constraint t_pkey")
            .with_said(
                Said::new("duplicate key value violates unique constraint \"t_pkey\"")
                    .with_sqlstate("23505")
                    .with_constraint("t_pkey"),
            );
        assert_eq!(quoting(duplicate.clone()), duplicate);
        let after = StoreError::refused(
            "the connection ended (error 22001) and could not be made again: error 28000",
        )
        .with_said(Said::new("role \"x\" does not exist").with_sqlstate("28000"))
        .with_closing(Said::new("value too long: \"ada\"").with_sqlstate("22001"));
        assert_eq!(
            quoting(after).to_string(),
            "the store refused: the connection ended (error 22001) and could not be made again: role \"x\" does not exist (error 28000)"
        );
    }

    #[test]
    fn a_reason_that_names_no_sqlstate_of_what_was_said_is_kept() {
        let unread = StoreError::refused("statement 1: syntax error at or near \"NOT\"")
            .with_said(Said::new("syntax error at or near \"NOT\"").with_sqlstate("42601"));
        assert_eq!(quoting(unread.clone()), unread);
        let driver = StoreError::unavailable("error connecting to server: refused")
            .with_said(Said::new("error connecting to server: refused"));
        assert_eq!(quoting(driver.clone()), driver);
        let silent = StoreError::unavailable(
            "the connection ended (the database said nothing within 300 ms) and could not be made again: error 08006",
        )
        .with_closing(Closing::Silent {
            waited: std::time::Duration::from_millis(300),
        });
        assert_eq!(quoting(silent.clone()), silent);
        let plain = StoreError::unavailable("the database did not answer within 300 ms");
        assert_eq!(quoting(plain.clone()), plain);
    }

    #[test]
    fn a_credential_a_database_s_message_quotes_is_withheld() {
        let refused = StoreError::refused("error 28000").with_said(
            Said::new("could not reach postgres://herald:hunter2@db.example/herald")
                .with_sqlstate("28000"),
        );
        let quoted = quoting(refused).to_string();
        assert!(
            quoted.starts_with("the store refused: could not reach "),
            "{quoted}"
        );
        assert!(quoted.ends_with(" (error 28000)"), "{quoted}");
        assert!(!quoted.contains("hunter2"), "{quoted}");
    }

    #[test]
    fn a_key_value_store_or_database_that_failed_is_one_that_could_not_be_reached() {
        assert_eq!(
            crate::StoreError::from(StoreError::unavailable("down")),
            crate::StoreError::unavailable("down")
        );
        assert_eq!(
            crate::StoreError::from(StoreError::refused("no such table: t")).to_string(),
            "the store could not be reached: the store refused: no such table: t"
        );
    }
}
