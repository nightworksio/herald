use std::fmt;
use std::future::Future;
use std::time::Duration;

use herald_compose::Reaching;
use herald_ports::{Asking as _, LATE, Outbound};
use http_body_util::BodyExt as _;
use lunarlight_http::{Headers, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_secret::SecretText;
use send_wrapper::SendWrapper;
use wstd::future::FutureExt as _;
use wstd::http::{Body, Client, Method};

/// An `Http` over `wasi:http`, reaching what one connection may. The component
/// host's own policy decides what else it may reach; an address the component
/// cannot resolve is not vetted here, as on a Worker.
#[derive(Debug, Clone)]
pub(super) struct WasiHttp {
    reaching: Reaching,
    timeout: Duration,
    body: usize,
}

impl WasiHttp {
    pub(super) fn new(reaching: Reaching, outbound: &Outbound) -> Self {
        Self {
            reaching,
            timeout: outbound.total.unsigned_abs(),
            body: outbound.body,
        }
    }
}

/// `body` read frame by frame to at most one byte past `most`, which the
/// response then holds as no body, so a larger answer is never held whole.
async fn read(body: Body, (url, most): (&SecretText, usize)) -> Result<Vec<u8>, HttpError> {
    let mut stream = body.into_boxed_body();
    let mut bytes = Vec::new();
    while bytes.len() <= most {
        let Some(frame) = stream.frame().await else {
            break;
        };
        if let Ok(data) = frame.map_err(|error| broken(url, error))?.into_data() {
            let room = most.saturating_add(1).saturating_sub(bytes.len());
            bytes.extend_from_slice(data.get(..room.min(data.len())).unwrap_or_default());
        }
    }
    Ok(bytes)
}

/// `url`'s connection broken off, for `reason`.
fn broken(url: &SecretText, reason: impl fmt::Display) -> HttpError {
    HttpError::new(UnansweredKind::Broken, url, reason.to_string())
}

fn method(request: &Request) -> Result<Method, HttpError> {
    Method::from_bytes(request.method.as_str().as_bytes())
        .map_err(|error| broken(&request.url, error))
}

impl Http for WasiHttp {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let reaching = self.reaching.clone();
        let timeout = self.timeout;
        let request = request.within(self.body);
        let at = request.url.clone();
        let exchange = async move {
            if let Some(unsent) = request.unsent() {
                return Err(unsent);
            }
            let url = reaching.admitted(&request.url)?;
            let mut asked = wstd::http::Request::builder()
                .method(method(&request)?)
                .uri(url.as_str());
            for (name, value) in &request.headers {
                asked = asked.header(name.as_str(), value.expose().as_str());
            }
            let asked = asked
                .body(wstd::http::Body::from(request.body.clone()))
                .map_err(|error| broken(&request.url, error))?;
            let mut client = Client::new();
            client.set_connect_timeout(timeout);
            client.set_first_byte_timeout(timeout);
            client.set_between_bytes_timeout(timeout);
            let (head, body) = client
                .send(asked)
                .await
                .map_err(|error| broken(&request.url, error))?
                .into_parts();
            let bytes = read(body, (&request.url, request.most)).await?;
            let headers = Headers::received(head.headers.iter().filter_map(|(name, value)| {
                Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
            }));
            Ok(Response::new(head.status.as_u16(), headers, bytes).within(request.most))
        };
        SendWrapper::new(async move {
            exchange
                .timeout(wstd::time::Duration::from(timeout))
                .await
                .map_err(|_| HttpError::new(UnansweredKind::TimedOut, &at, LATE))?
        })
    }
}
