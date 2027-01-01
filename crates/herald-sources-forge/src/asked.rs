//! A forge asked through Lunarlight's client, and what it answered told in
//! herald's words (ADR-0149).

use herald_core::status;
use herald_kinds::Unpolled;
use herald_ports::signed;
use herald_wire::SourceError;
use lunarlight_forge::{
    Api, Error, Flow, Kind, Limits, List, Listed, Raw, RawRead, ReadRaw, Step, run,
};
use lunarlight_http::{DynHttp, HttpError, Request, Response};
use lunarlight_secret::SecretText;

use crate::limited::limit_reached;
use crate::paging::REFUSED;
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

/// What asking a forge for `what` came to, its failure said as the stop of a
/// poll.
pub(crate) fn polled<T>(what: &'static str, asked: Result<T, Error>) -> Result<T, Unpolled> {
    asked.map_err(|error| unasked(what, &error).into())
}

/// `forge`'s API at `api`, asked as herald with `token`, each answer read
/// within `limits`.
pub(crate) fn at(
    forge: Forge,
    api: &str,
    token: Option<&Token>,
    limits: Limits,
) -> Result<Api, Error> {
    herald_wire::api::at(forge.into(), api, token.and_then(Token::carried), limits)
}

/// Whether `status` says the forge refused a call outright, as opposed to an
/// answer that may yet change: a timeout or a rate limit.
pub(crate) fn refusing(status: u16) -> bool {
    (400..500).contains(&status) && !matches!(status, 408 | 429)
}

/// That a forge has no `what`, or shows none.
pub(crate) const fn not_found(what: &'static str) -> SourceError {
    SourceError::Answered {
        what,
        status: status::NOT_FOUND,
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
        .ok_or(Unasked::Unread(not_found(what)))
}

/// The file `asked` reads of `what` through `http`, conditional on `etag`
/// where there is one: none where it is unchanged since.
pub(crate) async fn file(
    http: &(dyn DynHttp + '_),
    what: &'static str,
    asked: Result<ReadRaw, Error>,
    etag: Option<&str>,
) -> Result<Option<Raw>, Unasked> {
    let Some(etag) = etag else {
        return found(http, what, asked).await.map(Some);
    };
    let asked = asked.map(|read| read.conditional(etag));
    Ok(match found(http, what, asked).await? {
        RawRead::Read(raw) => Some(raw),
        RawRead::Unchanged => None,
    })
}

/// What the forge must say of `what`, and did not where `said` is none.
pub(crate) fn needed<T>(what: &'static str, said: Option<T>) -> Result<T, SourceError> {
    said.ok_or_else(|| SourceError::Unreadable {
        what,
        reason: Kind::Malformed.to_string(),
    })
}

/// `read`, or the status the forge refused it with: no token, a token
/// without the permission, or nothing there as the token sees. A rate limit
/// reached is no refusal.
pub(crate) fn refusable<T>(read: Result<T, Unasked>) -> Result<Result<T, u16>, Unasked> {
    match read {
        Err(Unasked::Unread(SourceError::Answered { status, .. })) if REFUSED.contains(&status) => {
            Ok(Err(status))
        }
        read => read.map(Ok),
    }
}

/// What the flow `asked` finds of `what` through `http`, or the status the
/// forge refused it with, as [`refusable`] tells one.
pub(crate) async fn allowed<F, T>(
    http: &(dyn DynHttp + '_),
    what: &'static str,
    asked: Result<F, Error>,
) -> Result<Result<T, u16>, Unasked>
where
    F: Flow<Error = Error, Output = Option<T>>,
{
    refusable(found(http, what, asked).await)
}

/// The request for the page numbered `number` of `list`.
pub(crate) fn numbered<T>(list: &mut List<T>, number: usize) -> Request {
    let mut request = list.start();
    request.url = SecretText::plain(format!("{}&page={number}", *request.url.expose()));
    request
}

/// What `answer`, one page of `list`, lists of `what`, whichever page it is:
/// `list` is read no further than one page.
pub(crate) fn paged<T>(
    what: &'static str,
    list: &mut List<T>,
    answer: Response,
) -> Result<Listed<T>, Unasked> {
    list.start();
    match list.answer(answer).map_err(|error| unasked(what, &error))? {
        Step::Done(Some(listed)) => Ok(listed),
        Step::Done(None) | Step::Send(_) => Err(Unasked::Unread(not_found(what))),
    }
}
