//! A connection answering each request from a script of paths.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use herald_ports::{Http, HttpError, Request, Response};

/// Answers each request with the body of the first path its URL holds,
/// `{}` where it holds none, and with a 503 where its URL holds the path
/// it says is unavailable.
#[derive(Debug, Clone, Default)]
pub(super) struct Answering {
    bodies: Arc<Vec<(&'static str, &'static str)>>,
    unavailable: Option<&'static str>,
}

impl Answering {
    /// Each path's body, and no path unavailable.
    pub(super) fn of(bodies: Vec<(&'static str, &'static str)>) -> Self {
        Self {
            bodies: Arc::new(bodies),
            unavailable: None,
        }
    }

    /// Every request answered `{}`, but those whose URL holds `path`.
    pub(super) fn unavailable(path: &'static str) -> Self {
        Self {
            unavailable: Some(path),
            ..Self::default()
        }
    }
}

/// A future that is pending once, so that another may run before it
/// is done.
struct Yielding(bool);

impl Future for Yielding {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

impl Http for Answering {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        Yielding(false).await;
        let url = request.url.expose().to_string();
        if self.unavailable.is_some_and(|path| url.contains(path)) {
            return Ok(Response {
                status: 503,
                headers: Vec::new(),
                body: Vec::new(),
            });
        }
        let body = self
            .bodies
            .iter()
            .find(|(path, _)| url.contains(path))
            .map_or("{}", |(_, body)| body);
        Ok(Response {
            status: 200,
            headers: Vec::new(),
            body: body.as_bytes().to_vec(),
        })
    }
}
