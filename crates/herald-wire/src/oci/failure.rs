//! Why asking a registry failed, as the key of an `oci` source's table to
//! look at and herald's own words.

use herald_core::ReadFailure;
use lunarlight_http::{DynHttp, Flow, Http as _, Step};
use lunarlight_oci::{Error, Kind};

use super::reached::Reached;
use super::wire;
use crate::SourceError;

/// The key a failure names where the registry is at fault.
pub(super) const REGISTRY: &str = "registry";

/// The key a failure names where the registry's token service is.
pub(super) const AUTH: &str = "auth";

/// The key a failure names where a host the registry keeps its blobs on is.
pub(super) const BLOBS: &str = "blobs";

/// The key a failure names where the credential asked with is refused.
pub(super) const REFUSED: &str = "token";

/// Why asking the registry failed: the key of an `oci` source's table to
/// look at, why, whether the registry could not be reached at all, and the
/// status it refused with, where it answered one that is no success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The key of an `oci` source's table to look at.
    pub key: &'static str,
    /// Why it failed.
    pub why: String,
    /// Whether the registry could not be reached at all.
    pub unreachable: bool,
    /// The status the registry or its token service answered with, where
    /// it answered one that is no success.
    pub status: Option<u16>,
}

impl Failure {
    /// A failure at `key`, for `why`.
    #[must_use]
    pub fn at(key: &'static str, why: impl Into<String>) -> Self {
        Self {
            key,
            why: why.into(),
            unreachable: false,
            status: None,
        }
    }

    /// A failure at `key`, the registry having answered with `status`, for
    /// `why`.
    #[must_use]
    pub fn answered(key: &'static str, status: u16, why: impl Into<String>) -> Self {
        Self {
            status: Some(status),
            ..Self::at(key, why)
        }
    }

    /// A failure at `key`, the registry not reached, as `error` says.
    #[must_use]
    pub fn unreached(key: &'static str, error: impl std::fmt::Display) -> Self {
        Self {
            unreachable: true,
            ..Self::at(key, error.to_string())
        }
    }

    /// A failure at `key`, as `error` says.
    #[must_use]
    pub fn read(key: &'static str, error: &SourceError) -> Self {
        match error {
            SourceError::Answered { status, .. } => Self::answered(key, *status, error.to_string()),
            error => Self::at(key, error.to_string()),
        }
    }

    /// A failure at `key`, the registry having answered that it has no
    /// `what`.
    #[must_use]
    pub(super) fn missing(key: &'static str, what: &'static str) -> Self {
        let status = herald_core::status::NOT_FOUND;
        Self::read(key, &SourceError::Answered { what, status })
    }

    /// Whether the registry or its token service refused the credential
    /// asked with, or asked for one where none was given.
    #[must_use]
    pub fn refused(&self) -> bool {
        self.key == REFUSED
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

impl ReadFailure for Failure {
    fn reached(&self) -> bool {
        !self.unreachable
    }

    fn status(&self) -> Option<u16> {
        self.status
    }
}

/// What a token service whose realm names no web address, or names a user
/// beside it, is shown as, as a realm may carry a credential.
pub(super) const UNPARSED: &str = "an address that is not a web URL";

/// What a flow stopped on: Lunarlight's error, and the key of an `oci`
/// source's table that names whom its last request asked.
#[derive(Debug)]
pub(super) struct Stopped {
    pub(super) error: Error,
    pub(super) asked: &'static str,
}

/// What `flow` finds of `reached`, each request it asks for sent through
/// `http`.
pub(super) async fn found<F: Flow<Error = Error>>(
    reached: &Reached,
    http: &dyn DynHttp,
    flow: Result<F, Error>,
) -> Result<F::Output, Stopped> {
    let asked = REGISTRY;
    let mut flow = flow.map_err(|error| Stopped { error, asked })?;
    let mut request = flow.start();
    loop {
        let asked = reached.party(&request.url.expose());
        let stopped = |error| Stopped { error, asked };
        let response = http
            .send(request)
            .await
            .map_err(|error| stopped(error.into()))?;
        match flow.answer(response).map_err(stopped)? {
            Step::Send(next) => request = next,
            Step::Done(found) => return Ok(found),
        }
    }
}

impl Stopped {
    /// The failure it is: at the party asked where nothing answered, at the
    /// credential or the token service where that is at fault, and at `key`
    /// where reading `what` failed, asked with a token of `scope`.
    pub(super) fn failure(&self, key: &'static str, what: &'static str, scope: &str) -> Failure {
        let error = &self.error;
        if let Some(unanswered) = error.unanswered_by() {
            return Failure::unreached(self.asked, unanswered);
        }
        match (error.reason(), error.status(), error.origin()) {
            (kind @ (Kind::Unauthorized | Kind::Answered), Some(status), Some(origin)) => {
                Failure::answered(
                    if kind == Kind::Unauthorized {
                        REFUSED
                    } else {
                        AUTH
                    },
                    status,
                    format!(
                        "the token service at {origin} answered {status}; check username and token"
                    ),
                )
            }
            (Kind::Unauthorized, Some(status), None) => Failure::answered(
                REFUSED,
                status,
                format!(
                    "the registry answered {status} with the credential its challenge asked for; give a username and token that may read {scope}"
                ),
            ),
            (Kind::NoCredentials, ..) => Failure::at(
                REFUSED,
                "the registry asks for a username and password; give username and token",
            ),
            (Kind::UntrustedRealm | Kind::BadChallenge, _, origin) => Failure::at(
                AUTH,
                format!(
                    "the registry sends its tokens from {}, which is neither its own origin nor auth's; set auth to that service's base URL where it is the registry's own",
                    origin.unwrap_or(UNPARSED)
                ),
            ),
            (_, _, Some(_)) => Failure::read(AUTH, &unread(wire::TOKEN, error)),
            _ => Failure::read(key, &unread(what, error)),
        }
    }
}

/// Why `what` was not read, as `error` says.
fn unread(what: &'static str, error: &Error) -> SourceError {
    if let Some(limit) = error.most() {
        return SourceError::TooLarge { what, limit };
    }
    match error.status() {
        Some(status) => SourceError::Answered { what, status },
        None => SourceError::Unreadable {
            what,
            reason: error.reason().to_string(),
        },
    }
}
