//! A forge asked through Lunarlight's client, and what it answered told in
//! herald's words (ADR-0149).

use herald_core::itself::USER_AGENT;
use herald_core::status;
use herald_kinds::Unpolled;
use herald_ports::signed;
use herald_wire::SourceError;
use lunarlight_forge::{Api, Error, Flow, Kind, Limits, Raw, RawRead, ReadRaw, run};
use lunarlight_http::{DynHttp, HttpError};

use crate::limited::limit_reached;
use crate::{Forge, Token};

/// Why a forge gave no answer herald reads.
pub(crate) enum Unasked {
    /// Nothing answered.
    Unreachable(HttpError),
    /// It answered, or was not asked, as this says.
    Unread(SourceError),
}

impl From<Unasked> for Unpolled {
    /// The stop of a poll: a rate limit reached as one, and any other
    /// failure by its status (ADR-0125).
    fn from(unasked: Unasked) -> Self {
        match unasked {
            Unasked::Unreachable(error) => Self::unreachable(error),
            Unasked::Unread(error) => Self::unread(error),
        }
    }
}

/// `error` of asking a forge for `what`.
pub(crate) fn unasked(what: &'static str, error: &Error) -> Unasked {
    if let Some(unanswered) = error.unanswered_by() {
        return Unasked::Unreachable(unanswered.clone());
    }
    Unasked::Unread(if error.reason() == Kind::RateLimited {
        SourceError::RateLimited {
            reason: limit_reached(what, error.retry_after().and_then(signed)),
        }
    } else {
        SourceError::of_forge(what, error)
    })
}

/// `forge`'s API at `api`, asked as herald with `token`, each answer read
/// within `limits`.
pub(crate) fn at(
    forge: Forge,
    api: &str,
    token: Option<&Token>,
    limits: Limits,
) -> Result<Api, Error> {
    let asked = Api::at_allowing_http(forge.into(), api)?
        .identified(USER_AGENT)
        .limits(limits);
    match token.and_then(Token::carried) {
        Some(token) => asked.token(token),
        None => Ok(asked),
    }
}

/// What the flow `asked` finds of `what` through `http`: nothing there is
/// said as the 404 it was answered with.
pub(crate) async fn found<F, T>(
    http: &(dyn DynHttp + '_),
    what: &'static str,
    asked: Result<F, Error>,
) -> Result<T, Unasked>
where
    F: Flow<Error = Error, Output = Option<T>>,
{
    let refused = |error: Error| unasked(what, &error);
    run(asked.map_err(refused)?, http)
        .await
        .map_err(refused)?
        .ok_or(Unasked::Unread(SourceError::Answered {
            what,
            status: status::NOT_FOUND,
        }))
}

/// The file `asked` reads of `what` through `http`, conditional on `etag`
/// where there is one: none where it is unchanged since. A forge that says
/// so of a file asked with no `etag` answered with no file.
pub(crate) async fn file(
    http: &(dyn DynHttp + '_),
    what: &'static str,
    asked: Result<ReadRaw, Error>,
    etag: Option<&str>,
) -> Result<Option<Raw>, Unasked> {
    let asked = asked.map(|read| match etag {
        Some(etag) => read.conditional(etag),
        None => read,
    });
    match found(http, what, asked).await? {
        RawRead::Read(raw) => Ok(Some(raw)),
        RawRead::Unchanged if etag.is_some() => Ok(None),
        RawRead::Unchanged => Err(Unasked::Unread(SourceError::Answered {
            what,
            status: status::NOT_MODIFIED,
        })),
    }
}
