use std::time::{Duration, Instant};

use crate::check::Failure;

/// How long a check waits for a service to show what herald did.
pub(crate) const SETTLE: Duration = Duration::from_secs(180);
/// How long it waits between two looks.
pub(crate) const BETWEEN: Duration = Duration::from_secs(5);

/// What `look` finds, looking every [`BETWEEN`] until it finds something or
/// `within` has passed; a look that fails ends the wait at once.
pub(crate) fn eventually<T>(
    within: Duration,
    what: &str,
    mut look: impl FnMut() -> Result<Option<T>, Failure>,
) -> Result<T, Failure> {
    let started = Instant::now();
    loop {
        if let Some(found) = look()? {
            return Ok(found);
        }
        if started.elapsed() >= within {
            return Err(Failure::new(format!(
                "{what} was not seen within {} seconds",
                within.as_secs()
            )));
        }
        std::thread::sleep(BETWEEN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_found_value_ends_the_wait() {
        let mut looks = 0;
        let found = eventually(Duration::ZERO, "it", || {
            looks += 1;
            Ok(Some(looks))
        });
        assert_eq!(found, Ok(1));
    }

    #[test]
    fn nothing_found_in_time_fails() {
        assert_eq!(
            eventually::<()>(Duration::ZERO, "the post", || Ok(None)),
            Err(Failure::new("the post was not seen within 0 seconds"))
        );
    }

    #[test]
    fn a_failed_look_ends_the_wait() {
        assert_eq!(
            eventually::<()>(SETTLE, "it", || Err(Failure::new("refused"))),
            Err(Failure::new("refused"))
        );
    }
}
