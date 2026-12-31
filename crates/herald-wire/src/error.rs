use std::fmt;

use herald_core::{Problem, ReadFailure, status};
use lunarlight_forge::{Error, Kind};

/// Why a forge is asked for nothing where what is named is nothing it has.
const UNNAMED: &str = "it names nothing the forge has; check the names and ids the config gives";

/// Why a forge is asked for nothing where its API is at no address a request
/// goes to.
const UNADDRESSED: &str =
    "the API's address is not a web address that names no user, no query and no fragment";

/// Why what a source was handed could not become events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    /// The input is larger than a parser reads.
    TooLarge {
        /// What was read.
        what: &'static str,
        /// The most bytes read.
        limit: usize,
    },
    /// The input is not what the source sends.
    Unreadable {
        /// What was read.
        what: &'static str,
        /// Where and why it could not be read.
        reason: String,
    },
    /// The input reads, but makes no event.
    Invalid {
        /// What was read.
        what: &'static str,
        /// Why it makes no event.
        problem: Problem,
    },
    /// The source answered with a status that is not an answer.
    Answered {
        /// What was asked for.
        what: &'static str,
        /// The status.
        status: u16,
    },
    /// The source answered that the rate limit on its credential or address
    /// was reached, as the reason says, with when it resets where it said.
    RateLimited {
        /// What it said, in plain words.
        reason: String,
    },
}

impl SourceError {
    /// Lunarlight's `error` of asking a forge for `what`, one that came to an
    /// answer or was never asked, as herald words it.
    #[must_use]
    pub fn of_forge(what: &'static str, error: &Error) -> Self {
        if let Some(limit) = error.most() {
            return Self::TooLarge { what, limit };
        }
        if let (Kind::Declined, Some(said)) = (error.reason(), error.said()) {
            return Self::Unreadable {
                what,
                reason: format!("{}: {}", Kind::Declined, said.as_str()),
            };
        }
        if let Some(status) = error.status() {
            return Self::Answered { what, status };
        }
        let reason = match error.reason() {
            Kind::BadName | Kind::BadPath | Kind::BadRepository => UNNAMED.to_owned(),
            Kind::BadUrl => UNADDRESSED.to_owned(),
            kind => kind.to_string(),
        };
        Self::Unreadable { what, reason }
    }
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { what, limit } => {
                write!(f, "{what} is larger than the {limit} bytes herald reads")
            }
            Self::Unreadable { what, reason } => write!(f, "{what} could not be read: {reason}"),
            Self::Invalid { what, problem } => write!(f, "{what} makes no event: {problem}"),
            Self::Answered { what, status } => match status::remedy(*status) {
                Some(remedy) => write!(f, "{what} was answered with {status}; {remedy}"),
                None => write!(f, "{what} was answered with {status}"),
            },
            Self::RateLimited { reason } => f.write_str(reason),
        }
    }
}

impl ReadFailure for SourceError {
    fn status(&self) -> Option<u16> {
        match self {
            Self::Answered { status, .. } => Some(*status),
            _ => None,
        }
    }

    fn rate_limited(&self) -> bool {
        matches!(self, Self::RateLimited { .. })
    }
}
