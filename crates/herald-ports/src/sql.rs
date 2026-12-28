use lunarlight_store::{Answer, FailedKind, StoreError, Value};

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

/// What to do where the database asked is a standby.
const PRIMARY: &str = "give the store the address of the primary server, which takes its writes";

/// What `error` says, and where a standby answered, what mends it.
#[must_use]
pub fn mended(error: &StoreError) -> String {
    match error.failed() {
        FailedKind::Standby => format!("{error}; {PRIMARY}"),
        _ => error.to_string(),
    }
}

/// A key-value store or a database that did not do what it was asked, as
/// a record that could not be read where what stands there is not one it
/// wrote, and as a store that could not be reached otherwise: for its
/// reason where it could not be reached, and for all it said where it
/// failed in another way.
impl From<StoreError> for crate::StoreError {
    fn from(error: StoreError) -> Self {
        match error.failed() {
            FailedKind::Unavailable => Self::unavailable(error.reason()),
            FailedKind::Foreign => Self::corrupt(error.reason()),
            _ => Self::unavailable(mended(&error)),
        }
    }
}

#[cfg(test)]
mod tests {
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
    fn a_key_value_store_or_database_that_failed_is_one_that_could_not_be_reached() {
        assert_eq!(
            crate::StoreError::from(StoreError::unavailable("down")),
            crate::StoreError::unavailable("down")
        );
        assert_eq!(
            crate::StoreError::from(StoreError::foreign("it holds no stamp")),
            crate::StoreError::corrupt("it holds no stamp")
        );
        assert_eq!(
            crate::StoreError::from(StoreError::refused("no such table: t")).to_string(),
            "the store could not be reached: the store refused: no such table: t"
        );
        assert_eq!(
            crate::StoreError::from(StoreError::standby("it is in recovery")).to_string(),
            "the store could not be reached: the store's server is not the one written to: it is in recovery; give the store the address of the primary server, which takes its writes"
        );
    }
}
