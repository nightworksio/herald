use herald_core::{Facts, Sent, Waits, status};
use herald_ports::Unread;
use jiff::SignedDuration;
use lunarlight_http::{DynHttp, Request, Response};
use lunarlight_mail::vendors::{Api, Error, Kind, Provider};

/// Sends the request `written` holds through `http`, and reads the answer
/// as the API that wrote it reads it; why it was not written, as herald
/// says a refusal, otherwise.
///
/// # Errors
///
/// When the request got no response at all.
pub(crate) async fn posted(
    http: &dyn DynHttp,
    written: Result<(Request, Api), Error>,
    waits: Waits,
) -> Result<Sent, Unread> {
    let (request, api) = match written {
        Ok(written) => written,
        Err(error) => return Ok(refused(&error, waits)),
    };
    let answer = http.send_boxed(request).await?;
    Ok(sent(&api, &answer, waits))
}

/// What `answer`, to a request `api` wrote, says, as herald records it:
/// landed, the provider's id for the message kept, where it took it; a
/// wait, the one it asked for or the one `waits` gives, where it asks to be
/// asked again; why it refused it otherwise.
pub(crate) fn sent(api: &Api, answer: &Response, waits: Waits) -> Sent {
    match api.read(answer) {
        Ok(taken) => Sent::Landed(Facts {
            message: taken.id().map(str::to_owned),
            thread: None,
            permalink: None,
        }),
        Err(error) => refused(&error, waits),
    }
}

/// What `error` means: a wait where the provider asks to be asked again,
/// or herald's refusal.
pub(crate) fn refused(error: &Error, waits: Waits) -> Sent {
    let asked = error
        .retry_after()
        .and_then(|wait| SignedDuration::try_from(wait).ok());
    match error.reason() {
        Kind::RateLimited => Sent::RetryAfter(asked.unwrap_or(waits.limited)),
        Kind::ProviderDown | Kind::Transient => Sent::RetryAfter(asked.unwrap_or(waits.outage)),
        _ => Sent::Refused(said(error)),
    }
}

/// `error` as herald says a refusal: the provider refusing the message with
/// its status and its own code for the refusal, and what may be done about
/// the status; why a request was not written, else.
fn said(error: &Error) -> String {
    let Some(answered) = error.status() else {
        return error.to_string();
    };
    let provider = error.provider();
    let refusal = match (provider, error.code()) {
        (Provider::Postmark, Some(code)) => {
            format!("{provider} refused it with {answered}: error code {code}")
        }
        (_, Some(code)) => format!("{provider} refused it with {answered}: {code}"),
        (_, None) => format!("{provider} refused it with {answered}"),
    };
    match status::remedy(answered) {
        Some(remedy) => format!("{refusal}; {remedy}"),
        None => refusal,
    }
}
