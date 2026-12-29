use wasip2::exports::http::incoming_handler::{IncomingRequest, ResponseOutparam};
use wasip2::http::types::{Fields, IncomingBody, Method, OutgoingBody, OutgoingResponse};
use wasip2::io::streams::StreamError;

use herald_app::HostRequest;
use herald_flows::Admission;
use http::Response;

use super::served::{Started, unstarted};

const CHUNK: u64 = 64 * 1024;

fn method_of(method: &Method) -> String {
    match method {
        Method::Get => "GET".to_owned(),
        Method::Head => "HEAD".to_owned(),
        Method::Post => "POST".to_owned(),
        Method::Put => "PUT".to_owned(),
        Method::Delete => "DELETE".to_owned(),
        Method::Connect => "CONNECT".to_owned(),
        Method::Options => "OPTIONS".to_owned(),
        Method::Trace => "TRACE".to_owned(),
        Method::Patch => "PATCH".to_owned(),
        Method::Other(other) => other.clone(),
    }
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

/// Sends `answered`, with the length of its body but where it has none for a
/// `HEAD`, `head`: its length is then the one a `GET` is answered with, which
/// is not known here.
fn respond(out: ResponseOutparam, answered: &Response<Vec<u8>>, head: bool) {
    let body = answered.body();
    let headers = Fields::new();
    if !(head && body.is_empty()) {
        let _ = headers.set("content-length", &[body.len().to_string().into_bytes()]);
    }
    for (name, value) in answered.headers() {
        let _ = headers.append(name.as_str(), value.as_bytes());
    }
    let response = OutgoingResponse::new(headers);
    let _ = response.set_status_code(answered.status().as_u16());
    let Ok(outgoing) = response.body() else {
        return;
    };
    ResponseOutparam::set(out, Ok(response));
    if let Ok(stream) = outgoing.write() {
        for chunk in body.chunks(4096) {
            if stream.blocking_write_and_flush(chunk).is_err() {
                break;
            }
        }
    }
    let _ = OutgoingBody::finish(outgoing, None);
}

/// Answers `request`, then does the work it leaves.
pub(super) async fn handled(request: IncomingRequest, out: ResponseOutparam) {
    let method = method_of(&request.method());
    let head = method == "HEAD";
    let target = request.path_with_query().unwrap_or_else(|| "/".to_owned());
    #[cfg(feature = "conformance")]
    if let Some(reply) = super::conformance::answered(&target).await {
        respond(out, &reply, head);
        return;
    }
    let mut headers: Vec<(String, String)> = request
        .headers()
        .entries()
        .into_iter()
        .filter_map(|(name, value)| Some((name, String::from_utf8(value).ok()?)))
        .collect();
    if !headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("host"))
        && let Some(authority) = request.authority()
    {
        headers.push(("host".to_owned(), authority));
    }
    let started = match Started::new() {
        Ok(started) => started,
        Err(why) => {
            respond(out, &unstarted(&why).response, head);
            return;
        }
    };
    let most = started.app().most_body();
    let read = request
        .consume()
        .ok()
        .and_then(|incoming| read(incoming, most));
    let broken = read.is_none();
    let asked = HostRequest {
        method,
        target,
        headers,
        body: read.unwrap_or_default(),
        peer: None,
        admission: Admission::Once,
    };
    let reached = if broken {
        started.app().broken(asked).await
    } else {
        started.app().reach(asked).await
    };
    started.logged(&reached);
    respond(out, &reached.response, head);
    if let Some(left) = reached.left {
        started.worked(left).await;
    }
}
