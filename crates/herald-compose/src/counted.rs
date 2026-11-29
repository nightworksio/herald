use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use herald_ports::{
    Binding, DynInfer, Heard, Http, HttpError, Infer, InferError, Inference, Request, Response,
    Scrubber,
};

use crate::host::Host;

/// An `Http` that counts each request it sends on a count it shares with
/// every other connection herald makes, so a host's limit on outbound
/// requests is kept, and makes each secret a request carries known to the
/// scrubber herald's log and output share, a token minted at run time
/// among them, each request heard where it is given what hears it
/// (ADR-0089).
#[derive(Debug, Clone)]
pub struct Counted<H> {
    http: H,
    made: Arc<AtomicUsize>,
    scrubber: Option<Scrubber>,
    heard: Heard,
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
        }
    }

    /// The same, each request it sends heard by `heard`.
    #[must_use]
    pub(crate) fn hearing(self, heard: Heard) -> Self {
        Self { heard, ..self }
    }
}

impl<H: Http> Http for Counted<H> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.made.fetch_add(1, Ordering::Relaxed);
        if let Some(scrubber) = &self.scrubber {
            scrubber.sent(&request);
        }
        self.heard.sending(&self.http, request).await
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
