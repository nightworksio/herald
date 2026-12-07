//! Why a read of a source failed, as the layer that reads its answers
//! says, so a source kind's poll stops on it without naming that layer
//! (ADR-0125).

use std::fmt;

/// Why a read of a source failed: whether the source was reached at
/// all, the status it answered with, and whether that was its rate limit.
pub trait ReadFailure: fmt::Display {
    /// Whether the source was reached at all.
    fn reached(&self) -> bool {
        true
    }

    /// The status the source answered with, where it answered one.
    fn status(&self) -> Option<u16>;

    /// Whether the source said the rate limit on its credential or address
    /// was reached.
    fn rate_limited(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Answered(u16);

    impl fmt::Display for Answered {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "answered {}", self.0)
        }
    }

    impl ReadFailure for Answered {
        fn status(&self) -> Option<u16> {
            Some(self.0)
        }
    }

    #[test]
    fn a_failure_that_names_only_its_status_was_reached_and_not_rate_limited() {
        let failure = Answered(503);
        assert!(failure.reached());
        assert!(!failure.rate_limited());
        assert_eq!(failure.status(), Some(503));
        assert_eq!(failure.to_string(), "answered 503");
    }
}
