//! A connection answering each request from a script of paths.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use herald_ports::{Http, HttpError, Request, Response};

/// Answers each request with the body of the first path its URL holds,
/// `{}` where it holds none.
#[derive(Debug, Clone, Default)]
pub(super) struct Answering(pub(super) Arc<Vec<(&'static str, &'static str)>>);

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
        let url = request.url.expose();
        let body = self
            .0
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
