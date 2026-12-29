//! The scheduled rounds a host with no timer of its own asks for over HTTP.

use herald_core::{bearer, media, status};
use lunarlight_secret::{Secret, same};

use crate::serving::{Answered, replied};

/// The variable naming the secret a request for a round carries, on a host
/// whose only way in is HTTP.
pub const ROUND_SECRET: &str = "HERALD_ROUND_SECRET";
/// What a round that ran is answered with.
const RAN: &str = "the round ran";

/// The answer to a request for a round that ran.
#[must_use]
pub fn ran() -> Answered {
    ran_as(media::TEXT, RAN)
}

/// The answer to a host's own timer for a round that ran: `body`, of the
/// media type `kind`, as the host reads one.
#[must_use]
pub fn ran_as(kind: &'static str, body: &str) -> Answered {
    replied(status::OK, kind, body)
}

/// A scheduled round a host with no timer of its own asks for over HTTP:
/// `POST /round/poll`, `/round/report`, `/round/merge` or
/// `/round/housekeep` under `[server] base`, carrying the secret as a
/// bearer token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Round {
    /// Every source polled, then every report due announced.
    Poll,
    /// Every report due announced, for a host that times reports apart
    /// from polls (ADR-0055).
    Report,
    /// The steps of every merge queue a merge round takes (ADR-0087).
    Merge,
    /// The store's housekeeping.
    Housekeep,
}

/// What a round asked for without its secret is refused with, kept for the
/// log.
#[must_use]
pub fn unasked() -> String {
    format!(
        "a round was asked without its secret; send it as Authorization: Bearer, and set {ROUND_SECRET} on the host where it is unset"
    )
}

impl Round {
    /// Every round.
    pub const ALL: [Self; 4] = [Self::Poll, Self::Report, Self::Merge, Self::Housekeep];

    /// Its path under `[server] base`, which a `POST` asks it at.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Poll => "/round/poll",
            Self::Report => "/round/report",
            Self::Merge => "/round/merge",
            Self::Housekeep => "/round/housekeep",
        }
    }

    /// Whether `authorization`, a request's header, holds `secret`. With no
    /// secret set no request is one, and the comparison reads every byte.
    #[must_use]
    pub fn allowed(authorization: Option<&str>, secret: Option<&Secret<String>>) -> bool {
        authorization
            .and_then(bearer)
            .zip(secret)
            .is_some_and(|(given, secret)| same(secret.expose().as_bytes(), given.as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_asked_without_its_secret_is_told_how_to_ask() {
        assert_eq!(
            unasked(),
            "a round was asked without its secret; send it as Authorization: Bearer, and set HERALD_ROUND_SECRET on the host where it is unset"
        );
    }

    #[test]
    fn each_round_is_asked_at_a_path_of_its_own() {
        assert_eq!(
            Round::ALL.map(Round::path),
            [
                "/round/poll",
                "/round/report",
                "/round/merge",
                "/round/housekeep"
            ]
        );
    }

    #[test]
    fn a_round_is_allowed_only_with_the_secret_that_is_set() {
        let secret = Secret::named("HERALD_ROUND_SECRET", "s3cret");
        assert!(Round::allowed(Some("Bearer s3cret"), Some(&secret)));
        assert!(!Round::allowed(Some("Bearer s3cres"), Some(&secret)));
        assert!(!Round::allowed(Some("Bearer s3cre"), Some(&secret)));
        let doubled = Secret::named("HERALD_ROUND_SECRET", "aa");
        assert!(!Round::allowed(Some("Bearer bb"), Some(&doubled)));
        assert!(!Round::allowed(Some("s3cret"), Some(&secret)));
        assert!(!Round::allowed(None, Some(&secret)));
        assert!(!Round::allowed(Some("Bearer s3cret"), None));
    }
}
