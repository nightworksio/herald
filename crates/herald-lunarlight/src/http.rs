//! herald's HTTP error, answers and client as Lunarlight's, and back.

use std::future::Future;

use herald_ports::{Http, HttpError, Response};
use lunarlight_http::UnansweredKind;

use crate::{Herald, Lunarlight, request_to_herald, request_to_lunarlight};

/// Why a Lunarlight request is refused before herald's client sends it.
const UNSENDABLE: &str = "herald cannot send the request";
/// Why herald refused a request, as Lunarlight's error says it.
const UNREACHABLE: &str = "it is not a host this destination may reach";
/// Why a request timed out, as Lunarlight's error says it.
const LATE: &str = "the host did not answer in time";

/// `error` as herald holds it: a request no client sends as it is written
/// as unsendable, a request not sent as herald's refusal of its URL, no
/// connection as itself, a time-out as itself, and a connection that broke
/// off, or any other way to go unanswered, as a host that could not be
/// reached.
#[must_use]
pub fn error_to_herald(error: &lunarlight_http::HttpError) -> HttpError {
    let reason = error.reason().to_owned();
    match error.unanswered() {
        UnansweredKind::Unsendable => HttpError::Unsendable { reason },
        UnansweredKind::Refused => HttpError::Refused {
            url: error.url().to_owned(),
        },
        UnansweredKind::Unconnected => HttpError::Unconnected { reason },
        UnansweredKind::TimedOut => HttpError::TimedOut,
        _ => HttpError::Unreachable { reason },
    }
}

/// `outcome`, of a request that reads at most `most` bytes of its body, as
/// herald holds it: a response without its body as herald's error for a
/// body larger than that.
///
/// # Errors
///
/// What the request came to, where it came to no whole response.
pub fn outcome_to_herald(
    outcome: Result<lunarlight_http::Response, lunarlight_http::HttpError>,
    most: usize,
) -> Result<Response, HttpError> {
    let response = outcome.map_err(|error| error_to_herald(&error))?;
    let lunarlight_http::Response {
        status,
        headers,
        body,
    } = response;
    let body = body.ok_or(HttpError::Larger { most, status })?;
    Ok(Response {
        status,
        headers: headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().as_str().to_owned()))
            .collect(),
        body,
    })
}

/// `outcome`, of a request to `url`, as Lunarlight holds it: herald's
/// refusal as a request not sent, an unsendable request as one, a host
/// that could not be reached as a connection that broke off, no connection
/// and a time-out as themselves, and a response larger than the request
/// reads as one with its status and without its body.
///
/// # Errors
///
/// What the request came to, where it came to no response.
pub fn outcome_to_lunarlight(
    outcome: Result<Response, HttpError>,
    url: &lunarlight_secret::SecretText,
) -> Result<lunarlight_http::Response, lunarlight_http::HttpError> {
    let error = match outcome {
        Ok(response) => return Ok(crate::response_to_lunarlight(response)),
        Err(error) => error,
    };
    let (unanswered, reason) = match &error {
        HttpError::Refused { .. } => (UnansweredKind::Refused, UNREACHABLE),
        HttpError::Unsendable { reason } => (UnansweredKind::Unsendable, reason.as_str()),
        HttpError::Unreachable { reason } => (UnansweredKind::Broken, reason.as_str()),
        HttpError::Unconnected { reason } => (UnansweredKind::Unconnected, reason.as_str()),
        HttpError::TimedOut => (UnansweredKind::TimedOut, LATE),
        HttpError::Larger { status, .. } => {
            return Ok(lunarlight_http::Response {
                status: *status,
                headers: lunarlight_http::Headers::new(),
                body: None,
            });
        }
    };
    Err(lunarlight_http::HttpError::new(unanswered, url, reason))
}

impl<H: lunarlight_http::Http> Http for Herald<H> {
    fn send(
        &self,
        request: herald_ports::Request,
    ) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let most = request.most;
        let bridged = request_to_lunarlight(request);
        async move {
            let request = bridged.map_err(|unbridged| HttpError::Unconnected {
                reason: format!("{UNSENDABLE}: {unbridged}"),
            })?;
            outcome_to_herald(self.0.send(request).await, most)
        }
    }
}

impl<H: Http> lunarlight_http::Http for Lunarlight<H> {
    fn send(
        &self,
        request: lunarlight_http::Request,
    ) -> impl Future<Output = Result<lunarlight_http::Response, lunarlight_http::HttpError>> + Send
    {
        let url = request.url.clone();
        let unsendable = request.unsendable();
        let bridged = request_to_herald(request);
        async move {
            if let Some(refused) = unsendable {
                return Err(refused);
            }
            let request = bridged.map_err(|unbridged| {
                lunarlight_http::HttpError::new(
                    UnansweredKind::Refused,
                    &url,
                    format_args!("{UNSENDABLE}: {unbridged}"),
                )
            })?;
            outcome_to_lunarlight(self.0.send(request).await, &url)
        }
    }
}

#[cfg(test)]
mod tests;
