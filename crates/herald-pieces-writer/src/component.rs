//! The component: a request read, answered and done in Spin's key-value
//! store.

use herald_core::status;
use herald_pieces::{STORE, Step};
use herald_spin::{key_value, variables};
use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};
use wasip2::http::types::{Fields, IncomingBody, Method, OutgoingBody, OutgoingResponse};
use wasip2::io::streams::StreamError;

use crate::asked::{MOST_BODY, SECRET, asked};

const CHUNK: u64 = 64 * 1024;

struct Writer;

impl Guest for Writer {
    fn handle(request: IncomingRequest, out: ResponseOutparam) {
        let (status, text) = answered(&request);
        respond(out, status, &text);
    }
}

wasip2::http::proxy::export!(Writer);

/// The status and text `request` is answered with, once what it asks is
/// done.
fn answered(request: &IncomingRequest) -> (u16, String) {
    let method = match request.method() {
        Method::Put => "PUT",
        Method::Delete => "DELETE",
        _ => "",
    };
    let path = request.path_with_query().unwrap_or_default();
    let authorization = request
        .headers()
        .get("authorization")
        .into_iter()
        .find_map(|value| String::from_utf8(value).ok());
    let held = variables::get(SECRET).ok();
    let Some(body) = request
        .consume()
        .ok()
        .and_then(|incoming| read(incoming, MOST_BODY))
    else {
        return (status::BAD_REQUEST, "its body could not be read".to_owned());
    };
    match asked(
        method,
        &path,
        authorization.as_deref(),
        held.as_deref(),
        &body,
    ) {
        Ok(asked) => match done(&asked.steps) {
            Ok(()) => (status::OK, asked.said),
            Err(reason) => (status::SERVER_ERROR, reason),
        },
        Err(refused) => (refused.status, refused.reason),
    }
}

/// `steps` done in the store, in order, or why one could not be.
fn done(steps: &[Step<'_>]) -> Result<(), String> {
    let store = key_value::Store::open(STORE)
        .map_err(|error| format!("the key-value store {STORE} could not be opened: {error:?}"))?;
    for step in steps {
        let (key, result) = match step {
            Step::Set(key, piece) => (key, store.set(key, piece)),
            Step::Delete(key) => (key, store.delete(key)),
        };
        result.map_err(|error| format!("{key} could not be written: {error:?}"))?;
    }
    Ok(())
}

/// The body of `incoming`, read no further than one byte past `most`, or
/// `None` where it cannot be read.
fn read(incoming: IncomingBody, most: usize) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    {
        let stream = incoming.stream().ok()?;
        loop {
            match stream.blocking_read(CHUNK) {
                Ok(chunk) => {
                    body.extend_from_slice(&chunk);
                    if body.len() > most {
                        return Some(body);
                    }
                }
                Err(StreamError::Closed) => break,
                Err(StreamError::LastOperationFailed(_)) => return None,
            }
        }
    }
    drop(IncomingBody::finish(incoming));
    Some(body)
}

fn respond(out: ResponseOutparam, status: u16, text: &str) {
    let headers = Fields::new();
    let _ = headers.set("content-type", &[b"text/plain; charset=utf-8".to_vec()]);
    let _ = headers.set("content-length", &[text.len().to_string().into_bytes()]);
    let response = OutgoingResponse::new(headers);
    let _ = response.set_status_code(status);
    let Ok(outgoing) = response.body() else {
        return;
    };
    ResponseOutparam::set(out, Ok(response));
    if let Ok(stream) = outgoing.write() {
        let _ = stream.blocking_write_and_flush(text.as_bytes());
    }
    let _ = OutgoingBody::finish(outgoing, None);
}
