use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use std::fmt;

use herald_ports::{
    Binding, DynInfer, DynTimer, Heard, Http, HttpError, Infer, InferError, Inference, Outbound,
    Request, Response, Retry, Scrubber,
};

use crate::host::Host;

/// An `Http` that counts each request it sends on a count it shares with
/// every other connection herald makes, so a host's limit on outbound
/// requests is kept, and makes each secret a request carries known to the
/// scrubber herald's log and output share, a token minted at run time
/// among them, each request heard where it is given what hears it
/// (ADR-0089), and a request it may repeat sent again as its retry says
/// where it is given what waits (ADR-0125).
#[derive(Debug, Clone)]
pub struct Counted<H> {
    http: H,
    made: Arc<AtomicUsize>,
    scrubber: Option<Scrubber>,
    heard: Heard,
    retrying: Retrying,
}

/// How a connection sends a request again: its settings, and what waits
/// between sendings, where the host gives one; none is sent again where it
/// gives none (ADR-0125).
#[derive(Clone)]
pub struct Retrying {
    retry: Retry,
    timer: Option<Arc<dyn DynTimer + Send + Sync>>,
}

impl Retrying {
    /// Nothing sent again.
    pub const NEVER: Self = Self {
        retry: Retry::NEVER,
        timer: None,
    };

    /// Sending again as `retry` says, waiting on `timer` where there is one.
    #[must_use]
    pub const fn new(retry: Retry, timer: Option<Arc<dyn DynTimer + Send + Sync>>) -> Self {
        Self { retry, timer }
    }

    /// Sending again as `outbound` says, waiting on what `host` offers.
    #[must_use]
    pub(crate) fn of<H: Host>(host: &H, outbound: &Outbound) -> Self {
        Self::new(outbound.retry, host.timer())
    }
}

impl fmt::Debug for Retrying {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Retrying")
            .field("retry", &self.retry)
            .field("waits", &self.timer.is_some())
            .finish()
    }
}

impl<H> Counted<H> {
    /// `http`, counting each request on `made`.
    #[must_use]
    pub(crate) const fn new(http: H, made: Arc<AtomicUsize>) -> Self {
        Self {
            http,
            made,
            scrubber: None,
            heard: Heard::DEAF,
            retrying: Retrying::NEVER,
        }
    }

    /// `http`, counting each request on `made`, each secret it sends known
    /// to `scrubber`.
    #[must_use]
    pub(crate) const fn scrubbed(http: H, made: Arc<AtomicUsize>, scrubber: Scrubber) -> Self {
        Self {
            http,
            made,
            scrubber: Some(scrubber),
            heard: Heard::DEAF,
            retrying: Retrying::NEVER,
        }
    }

    /// The same, each request it sends heard by `heard`.
    #[must_use]
    pub(crate) fn hearing(self, heard: Heard) -> Self {
        Self { heard, ..self }
    }

    /// The same, a request it may repeat sent again as `retrying` says.
    #[must_use]
    pub(crate) fn retrying(self, retrying: Retrying) -> Self {
        Self { retrying, ..self }
    }
}

impl<H: Http> Counted<H> {
    async fn once(&self, request: Request) -> Result<Response, HttpError> {
        self.made.fetch_add(1, Ordering::Relaxed);
        if let Some(scrubber) = &self.scrubber {
            scrubber.sent(&request);
        }
        self.heard.sending(&self.http, request).await
    }
}

impl<H: Http> Http for Counted<H> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let Some(timer) = self.retrying.timer.as_ref().filter(|_| request.repeats()) else {
            return self.once(request).await;
        };
        let mut sent = 0;
        loop {
            let answer = self.once(request.clone()).await;
            let Some(wait) = self.retrying.retry.wait(sent, &answer) else {
                return answer;
            };
            timer.sleep_boxed(wait.unsigned_abs()).await;
            sent += 1;
        }
    }
}

/// What reaches each model `host` runs beside herald, by the model's name
/// and binding, each inference counted on `made` (ADR-0059).
pub(crate) fn binding<'h, H: Host>(
    host: &'h H,
    made: &'h Arc<AtomicUsize>,
) -> impl FnMut(&str, Binding<'_>) -> Result<Arc<dyn DynInfer>, String> + 'h {
    move |name, binding| bound(host.inference(binding), name, made)
}

/// `infer`, the model `name` its host runs, each inference counted on
/// `made`; or why its host runs no such model (ADR-0059).
pub(crate) fn bound(
    infer: Result<Arc<dyn DynInfer>, String>,
    name: &str,
    made: &Arc<AtomicUsize>,
) -> Result<Arc<dyn DynInfer>, String> {
    let infer = infer.map_err(|why| format!("the model {name} is not run here: {why}"))?;
    Ok(Arc::new(Counted::new(infer, Arc::clone(made))))
}

impl Infer for Counted<Arc<dyn DynInfer>> {
    async fn infer(&self, inference: Inference) -> Result<Vec<u8>, InferError> {
        self.made.fetch_add(1, Ordering::Relaxed);
        self.http.infer_boxed(inference).await
    }
}

#[cfg(test)]
mod tests {
    use herald_ports::{Method, SecretText};

    use super::*;

    struct Answering;

    impl Http for Answering {
        fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
            std::future::ready(Ok(Response {
                status: 204,
                headers: Vec::new(),
                body: Vec::new(),
            }))
        }
    }

    #[test]
    fn each_request_sent_is_counted_on_the_shared_count() {
        let made = Arc::new(AtomicUsize::new(0));
        let one = Counted::new(Answering, Arc::clone(&made));
        let other = Counted::new(Answering, Arc::clone(&made));
        let request = || Request::new(Method::Get, SecretText::plain("https://forge.example/"));
        let sent = pollster::block_on(async {
            [
                one.send(request()).await,
                other.send(request()).await,
                one.send(request()).await,
            ]
        });
        assert!(
            sent.iter()
                .all(|sent| sent.as_ref().is_ok_and(|response| response.status == 204))
        );
        assert_eq!(made.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn each_request_a_hearing_count_sends_is_heard_and_a_deaf_one_hears_none() {
        let heard = Heard::hearing(herald_testing::FakeClock::at(jiff::Timestamp::UNIX_EPOCH));
        let made = Arc::new(AtomicUsize::new(0));
        let hearing = Counted::new(Answering, Arc::clone(&made)).hearing(heard.clone());
        let deaf = Counted::scrubbed(
            Answering,
            Arc::clone(&made),
            Scrubber::new(herald_config::Log::SCRUB_FROM),
        );
        let request = || Request::new(Method::Get, SecretText::plain("https://forge.example/x"));
        pollster::block_on(async {
            assert!(hearing.send(request()).await.is_ok());
            assert!(deaf.send(request()).await.is_ok());
        });
        assert_eq!(made.load(Ordering::Relaxed), 2);
        assert_eq!(heard.noted().len(), 1);
    }

    struct Failing {
        answers: std::sync::Mutex<Vec<Result<Response, HttpError>>>,
    }

    impl Http for Failing {
        fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
            let next = self.answers.lock().unwrap().remove(0);
            std::future::ready(next)
        }
    }

    fn status(status: u16) -> Response {
        Response {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    fn failing(answers: Vec<Result<Response, HttpError>>) -> Failing {
        Failing {
            answers: std::sync::Mutex::new(answers),
        }
    }

    #[test]
    fn a_request_it_may_repeat_is_sent_again_after_a_failure_that_may_pass() {
        let made = Arc::new(AtomicUsize::new(0));
        let timer = Arc::new(herald_testing::FakeTimer::default());
        let retrying = Retrying::new(Retry::STANDARD, Some(timer.clone()));
        let counted = Counted::new(
            failing(vec![
                Ok(status(502)),
                Err(HttpError::TimedOut),
                Ok(status(200)),
            ]),
            Arc::clone(&made),
        )
        .retrying(retrying);
        let request = Request::new(Method::Get, SecretText::plain("https://forge.example/x"));
        let answer = pollster::block_on(counted.send(request));
        assert_eq!(answer.map(|answer| answer.status), Ok(200));
        assert_eq!(made.load(Ordering::Relaxed), 3);
        assert_eq!(
            timer.waited(),
            [
                std::time::Duration::from_secs(1),
                std::time::Duration::from_secs(2)
            ]
        );
        let shown = format!("{:?}", Retrying::new(Retry::STANDARD, None));
        assert!(shown.starts_with("Retrying { retry: "), "{shown}");
        assert!(shown.ends_with("waits: false }"), "{shown}");
    }

    #[test]
    fn a_request_is_sent_once_where_it_may_not_repeat_nothing_waits_or_its_retries_run_out() {
        let sent = |retrying: Retrying, request: Request| {
            let made = Arc::new(AtomicUsize::new(0));
            let counted = Counted::new(
                failing(vec![Ok(status(503)), Ok(status(503)), Ok(status(503))]),
                Arc::clone(&made),
            )
            .retrying(retrying);
            let answer = pollster::block_on(counted.send(request));
            (
                answer.map(|answer| answer.status),
                made.load(Ordering::Relaxed),
            )
        };
        let timer = || {
            Some(Arc::new(herald_testing::FakeTimer::default()) as Arc<dyn DynTimer + Send + Sync>)
        };
        let get = || Request::new(Method::Get, SecretText::plain("https://forge.example/x"));
        let post = Request::new(Method::Post, SecretText::plain("https://chat.example/x"));
        assert_eq!(
            sent(Retrying::new(Retry::STANDARD, timer()), post),
            (Ok(503), 1)
        );
        assert_eq!(
            sent(Retrying::new(Retry::STANDARD, None), get()),
            (Ok(503), 1)
        );
        assert_eq!(sent(Retrying::NEVER, get()), (Ok(503), 1));
        assert_eq!(
            sent(Retrying::new(Retry::STANDARD, timer()), get()),
            (Ok(503), 3)
        );
        let query = Request::new(
            Method::Post,
            SecretText::plain("https://forge.example/graphql"),
        )
        .repeatable();
        assert_eq!(
            sent(Retrying::new(Retry::STANDARD, timer()), query),
            (Ok(503), 3)
        );
    }

    #[derive(Debug)]
    struct Running;

    impl Infer for Running {
        fn infer(
            &self,
            inference: Inference,
        ) -> impl Future<Output = Result<Vec<u8>, InferError>> + Send {
            std::future::ready(Ok(inference.model.into_bytes()))
        }
    }

    #[test]
    fn each_inference_of_a_bound_model_is_counted_and_an_unbound_one_refused() {
        let made = Arc::new(AtomicUsize::new(1));
        let running: Arc<dyn DynInfer> = Arc::new(Running);
        let infer = bound(Ok(running), "ai", &made).unwrap();
        let asked = Inference {
            model: "m".to_owned(),
            inputs: Vec::new(),
            tokens: 1,
            most: 1,
        };
        let answered = pollster::block_on(infer.infer_boxed(asked));
        assert_eq!(answered, Ok(b"m".to_vec()));
        assert_eq!(made.load(Ordering::Relaxed), 2);
        assert_eq!(
            bound(Err("no AI".to_owned()), "ai", &made).err().as_deref(),
            Some("the model ai is not run here: no AI")
        );
    }
}
