//! A conversation with a service, as Lunarlight's [`Flow`] writes one, sent
//! by herald, which hears of each request before it goes.

use lunarlight_http::{DynHttp, Flow, Http as _, HttpError, Request, Step};

/// What `flow` finds, each request it asks for sent through `http` once
/// `asking` has heard of it, so a caller whose flow fails knows which of its
/// requests it stopped on.
///
/// # Errors
///
/// As the flow fails, and the flow's error made of the client's where
/// nothing answered a request.
pub async fn run<F>(
    http: &(dyn DynHttp + '_),
    mut flow: F,
    mut asking: impl FnMut(&Request),
) -> Result<F::Output, F::Error>
where
    F: Flow,
    F::Error: From<HttpError>,
{
    let mut request = flow.start();
    loop {
        asking(&request);
        let response = http
            .send(request)
            .await
            .map_err(|error| flow.unanswered(error))?;
        match flow.answer(response)? {
            Step::Send(next) => request = next,
            Step::Done(found) => return Ok(found),
        }
    }
}
