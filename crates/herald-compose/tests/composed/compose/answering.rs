//! A connection answering each request from a script of paths.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use lunarlight_http::{Headers, Http, HttpError, Request, Response};

/// The listing of the root of the branch a store on GitHub or Forgejo keeps
/// its records on, and of the one a store on GitLab does, each with nothing
/// on it.
const ROOTS: [(&str, &str); 2] = [
    (
        "/git/trees/herald-state",
        r#"{"sha":"t","tree":[],"truncated":false}"#,
    ),
    ("/repository/tree", "[]"),
];

/// Answers each request with the body of the first path its URL holds,
/// a store's branch with nothing on it, `{}` where it holds none, and with a
/// 503 where its URL holds the path it says is unavailable.
#[derive(Debug, Clone, Default)]
pub(super) struct Answering {
    bodies: Arc<Vec<(&'static str, &'static str)>>,
    unavailable: Option<&'static str>,
    sent: Arc<AtomicUsize>,
}

impl Answering {
    /// Each path's body, and no path unavailable.
    pub(super) fn of(bodies: Vec<(&'static str, &'static str)>) -> Self {
        Self {
            bodies: Arc::new(bodies),
            unavailable: None,
            sent: Arc::default(),
        }
    }

    /// Every request answered `{}`, but those whose URL holds `path`.
    pub(super) fn unavailable(path: &'static str) -> Self {
        Self {
            unavailable: Some(path),
            ..Self::default()
        }
    }

    /// How many requests it was sent.
    pub(super) fn sent(&self) -> usize {
        self.sent.load(Ordering::SeqCst)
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
        self.sent.fetch_add(1, Ordering::SeqCst);
        Yielding(false).await;
        let url = request.url.expose().to_string();
        if self.unavailable.is_some_and(|path| url.contains(path)) {
            return Ok(Response::new(503, Headers::new(), Vec::new()));
        }
        let path = url.split('?').next().unwrap_or_default();
        let body = self
            .bodies
            .iter()
            .find(|(path, _)| url.contains(path))
            .or_else(|| ROOTS.iter().find(|(root, _)| path.ends_with(root)))
            .map_or("{}", |(_, body)| body);
        Ok(Response::new(200, Headers::new(), body.as_bytes().to_vec()))
    }
}
