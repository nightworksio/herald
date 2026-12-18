use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use herald_ports::{Binding, Heard, Outbound, Scrubs as _};
use jiff::Timestamp;
use lunarlight_clock::{Clock, DynTimer};
use lunarlight_http::{Http, HttpError, Request, Response};
use lunarlight_llm::{Answer, DynInfer, Error, Infer, Inference};
use lunarlight_pace::{Decision, Hint, Retry, Wait};
use lunarlight_redact::Learned;

use crate::host::Host;

/// An `Http` that counts each request it sends on a count it shares with
/// every other connection herald makes, so a host's limit on outbound
/// requests is kept, and makes each secret a request carries known to the
/// scrubber herald's log and output share, a token minted at run time
/// among them, each request heard where it is given what hears it
/// (ADR-0089), and a request it may repeat sent again as its retry says
/// where it is given what waits, by Lunarlight's retrying (ADR-0125,
/// ADR-0143). A request carrying a secret no header carries is not sent,
/// and its error names the secret.
#[derive(Debug, Clone)]
pub struct Counted<H> {
    http: H,
    made: Arc<AtomicUsize>,
    scrubber: Option<Learned>,
    heard: Heard,
    retrying: Retrying,
}

/// How a connection sends a request again: its settings, what waits
/// between sendings, where the host gives one, and when the runs under way
/// are stopped, where the host stops them; none is sent again where it
/// gives nothing that waits (ADR-0125).
#[derive(Clone)]
pub struct Retrying {
    retry: Retry,
    timer: Option<Arc<dyn DynTimer + Send + Sync>>,
    deadlines: Option<Deadlines>,
}

impl Retrying {
    /// Nothing sent again.
    pub const NEVER: Self = Self {
        retry: Retry::NEVER,
        timer: None,
        deadlines: None,
    };

    /// Sending again as `retry` says, waiting on `timer` where there is one.
    #[must_use]
    pub const fn new(retry: Retry, timer: Option<Arc<dyn DynTimer + Send + Sync>>) -> Self {
        Self {
            retry,
            timer,
            deadlines: None,
        }
    }

    /// Sending again as `outbound` says, waiting on what `host` offers.
    #[must_use]
    pub(crate) fn of<H: Host>(host: &H, outbound: &Outbound) -> Self {
        Self::new(outbound.retry, host.timer())
    }

    /// The same, taking no wait that ends at or past the earliest of
    /// `deadlines`, where they are given.
    #[must_use]
    pub(crate) fn within(self, deadlines: Option<Deadlines>) -> Self {
        Self { deadlines, ..self }
    }
}

impl fmt::Debug for Retrying {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Retrying")
            .field("retry", &self.retry)
            .field("bounded", &self.deadlines.is_some())
            .field("waits", &self.timer.is_some())
            .finish()
    }
}

/// When the host stops each run under way, where it stops one, read on its
/// clock: a connection every run shares takes no wait to send a request
/// again that would end at or past the earliest (ADR-0125).
#[derive(Clone)]
pub(crate) struct Deadlines {
    clock: Arc<dyn Clock + Send>,
    held: Arc<Mutex<Vec<Timestamp>>>,
}

impl Deadlines {
    /// None held, read on `clock`.
    pub(crate) fn new(clock: impl Clock + Send + 'static) -> Self {
        Self {
            clock: Arc::new(clock),
            held: Arc::default(),
        }
    }

    /// `until`, where it is some, held among them until what this returns
    /// is dropped.
    pub(crate) fn hold(&self, until: Option<Timestamp>) -> Held {
        if let Some(until) = until {
            self.held
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(until);
        }
        Held {
            deadlines: self.clone(),
            until,
        }
    }

    /// The earliest held, where one is.
    fn earliest(&self) -> Option<Timestamp> {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .min()
            .copied()
    }
}

/// The host's clock, which Lunarlight's retry reads the deadlines on.
impl Clock for Deadlines {
    fn now(&self) -> Timestamp {
        self.clock.now()
    }
}

/// herald's decision whether a request is sent again, under the settings
/// it holds: an answer longer than its request reads, which comes without
/// its body, is not sent again, and every other answer is decided as the
/// settings decide it.
struct Deciding(Retry);

impl Decision for Deciding {
    fn decide(
        &self,
        sent: u32,
        answer: &Result<Response, HttpError>,
        hints: &[Hint],
    ) -> Option<Wait> {
        match answer {
            Ok(response) if response.body.is_none() => None,
            _ => self.0.decide(sent, answer, hints),
        }
    }
}

/// Each sending of a request a [`Counted`] sends again, as herald's one
/// sending: counted, its secrets known to the scrubber and heard.
struct Sending<'c, H>(&'c Counted<H>);

impl<H: Http> Http for Sending<'_, H> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.0.once(request)
    }
}

/// When the host stops one run, held among the [`Deadlines`] until it is
/// dropped.
#[must_use]
pub(crate) struct Held {
    deadlines: Deadlines,
    until: Option<Timestamp>,
}

impl Drop for Held {
    fn drop(&mut self) {
        let Some(until) = self.until else {
            return;
        };
        let mut held = self
            .deadlines
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = held.iter().position(|kept| *kept == until) {
            held.swap_remove(at);
        }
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
    pub(crate) const fn scrubbed(http: H, made: Arc<AtomicUsize>, scrubber: Learned) -> Self {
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
            scrubber.sent_in(&request);
        }
        self.heard.sending(&self.http, request).await
    }
}

impl<H: Http> Http for Counted<H> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        if let Some(unsendable) = request.unsendable() {
            return Err(unsendable);
        }
        let Some(timer) = self
            .retrying
            .timer
            .as_deref()
            .map(|timer| timer as &dyn DynTimer)
            .filter(|_| request.repeats())
        else {
            return self.once(request).await;
        };
        if let Some(scrubber) = &self.scrubber {
            scrubber.sent_in(&request);
        }
        let (client, decision) = (Sending(self), Deciding(self.retrying.retry));
        if let Some(deadlines) = self.retrying.deadlines.clone() {
            let retrying =
                lunarlight_pace::Retrying::deciding(client, deadlines.clone(), timer, decision)
                    .until_read(move || deadlines.earliest());
            retrying.send(request).await
        } else {
            let retrying =
                lunarlight_pace::Retrying::deciding_without_clock(client, timer, decision);
            retrying.send(request).await
        }
    }
}

/// What reaches each model `host` runs beside herald, by the model's name
/// and binding, each inference counted on `made` (ADR-0059).
pub(crate) fn binding<'h, H: Host>(
    host: &'h H,
    made: &'h Arc<AtomicUsize>,
) -> impl FnMut(&str, Binding<'_>) -> Result<Arc<dyn DynInfer + Send>, String> + 'h {
    move |name, binding| bound(host.inference(binding), name, made)
}

/// `infer`, the model `name` its host runs, each inference counted on
/// `made`; or why its host runs no such model (ADR-0059).
pub(crate) fn bound(
    infer: Result<Arc<dyn DynInfer + Send>, String>,
    name: &str,
    made: &Arc<AtomicUsize>,
) -> Result<Arc<dyn DynInfer + Send>, String> {
    let infer = infer.map_err(|why| format!("the model {name} is not run here: {why}"))?;
    Ok(Arc::new(Counted::new(infer, Arc::clone(made))))
}

impl Infer for Counted<Arc<dyn DynInfer + Send>> {
    async fn infer(&self, inference: &Inference) -> Result<Answer, Error> {
        self.made.fetch_add(1, Ordering::Relaxed);
        self.http.infer(inference).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use herald_ports::Asking as _;
    use jiff::SignedDuration;
    use lunarlight_http::{Headers, Method, UnansweredKind};
    use lunarlight_secret::SecretText;

    use super::*;

    struct Answering;

    impl Http for Answering {
        fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
            std::future::ready(Ok(Response::new(204, Headers::new(), Vec::new())))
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
            herald_ports::scrubber(herald_config::Log::SCRUB_FROM),
        );
        let request = || Request::new(Method::Get, SecretText::plain("https://forge.example/x"));
        pollster::block_on(async {
            assert!(hearing.send(request()).await.is_ok());
            assert!(deaf.send(request()).await.is_ok());
        });
        assert_eq!(made.load(Ordering::Relaxed), 2);
        assert_eq!(heard.noted().len(), 1);
    }

    #[test]
    fn a_minted_token_sent_again_is_held_until_its_expiry_and_the_margin() {
        let clock = herald_testing::FakeClock::at(jiff::Timestamp::UNIX_EPOCH);
        let scrubber = herald_ports::scrubber(herald_config::Log::SCRUB_FROM).timed(clock.clone());
        let counted = Counted::scrubbed(Answering, Arc::new(AtomicUsize::new(0)), scrubber.clone());
        let token = "minted-installation-token-of-the-app";
        let expires = jiff::Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1);
        let minted = lunarlight_secret::Secret::named("github_apps.release", token);
        scrubber.keep_until(&minted, expires);
        let request =
            Request::new(Method::Get, SecretText::plain("https://api.github.com/")).bearing(minted);
        pollster::block_on(async {
            assert!(counted.send(request.clone()).await.is_ok());
            clock.advance(SignedDuration::from_mins(50));
            assert!(counted.send(request).await.is_ok());
        });
        clock.advance(SignedDuration::from_mins(20));
        assert_eq!(scrubber.scrubbed(token), "[REDACTED:github_apps.release]");
        clock.advance(SignedDuration::from_mins(1));
        assert_eq!(scrubber.scrubbed(token), token);
    }

    #[test]
    fn a_request_carrying_a_secret_no_header_carries_is_not_sent_counted_or_heard() {
        let made = Arc::new(AtomicUsize::new(0));
        let heard = Heard::hearing(herald_testing::FakeClock::at(jiff::Timestamp::UNIX_EPOCH));
        let timer = Arc::new(herald_testing::FakeTimer::default());
        let scrubber = herald_ports::scrubber(herald_config::Log::SCRUB_FROM);
        let answers = failing(vec![Ok(status(200))]);
        let counted = Counted::scrubbed(answers, Arc::clone(&made), scrubber.clone())
            .hearing(heard.clone())
            .retrying(Retrying::new(Outbound::RETRY, Some(timer.clone())));
        let request = |token: &str| {
            Request::new(Method::Get, SecretText::plain("https://forge.example/x"))
                .bearing(lunarlight_secret::Secret::named("FORGE_TOKEN", token))
        };
        let answer = pollster::block_on(counted.send(request("token\n")));
        assert_eq!(
            answer.map_err(|error| error.to_string()),
            Err("https://forge.example/x cannot be sent as it is written: a header's value is ASCII, with no control byte but a tab and no white space at either end, at byte 12, in the secret FORGE_TOKEN".to_owned())
        );
        assert_eq!(made.load(Ordering::Relaxed), 0);
        assert_eq!(heard.noted().len(), 0);
        let sent = pollster::block_on(counted.send(request("carried-token")));
        assert_eq!(sent.map(|response| response.status).ok(), Some(200));
        assert_eq!(made.load(Ordering::Relaxed), 1);
        assert_eq!(heard.noted().len(), 1);
        assert_eq!(scrubber.scrubbed("carried-token"), "[REDACTED:FORGE_TOKEN]");
        assert_eq!(timer.waited(), Vec::<Duration>::new());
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
        Response::new(status, Headers::new(), Vec::new())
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
        let retrying = Retrying::new(Outbound::RETRY, Some(timer.clone()));
        let counted = Counted::new(
            failing(vec![
                Ok(status(502)),
                Err(HttpError::new(
                    UnansweredKind::TimedOut,
                    &SecretText::plain("https://forge.example/x"),
                    "no answer",
                )),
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
            [Duration::from_secs(1), Duration::from_secs(2)]
        );
        let shown = format!("{:?}", Retrying::new(Outbound::RETRY, None));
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
            sent(Retrying::new(Outbound::RETRY, timer()), post),
            (Ok(503), 1)
        );
        assert_eq!(
            sent(Retrying::new(Outbound::RETRY, None), get()),
            (Ok(503), 1)
        );
        assert_eq!(sent(Retrying::NEVER, get()), (Ok(503), 1));
        assert_eq!(
            sent(Retrying::new(Outbound::RETRY, timer()), get()),
            (Ok(503), 3)
        );
        let query = Request::new(
            Method::Post,
            SecretText::plain("https://forge.example/graphql"),
        )
        .repeatable();
        assert_eq!(
            sent(Retrying::new(Outbound::RETRY, timer()), query),
            (Ok(503), 3)
        );
    }

    #[test]
    fn a_wait_that_would_end_when_a_run_under_way_is_stopped_is_not_taken() {
        let now = jiff::Timestamp::UNIX_EPOCH;
        let deadlines = Deadlines::new(herald_testing::FakeClock::at(now));
        let at = |seconds| now.checked_add(SignedDuration::from_secs(seconds)).ok();
        let sent = |deadlines: &Deadlines| {
            let made = Arc::new(AtomicUsize::new(0));
            let timer = Arc::new(herald_testing::FakeTimer::default());
            let retrying =
                Retrying::new(Outbound::RETRY, Some(timer.clone())).within(Some(deadlines.clone()));
            let counted = Counted::new(
                failing(vec![Ok(status(503)), Ok(status(503)), Ok(status(503))]),
                Arc::clone(&made),
            )
            .retrying(retrying);
            let request = Request::new(Method::Get, SecretText::plain("https://forge.example/x"));
            let answer = pollster::block_on(counted.send(request));
            assert_eq!(answer.map(|answer| answer.status), Ok(503));
            (made.load(Ordering::Relaxed), timer.waited().len())
        };
        assert_eq!(sent(&deadlines), (3, 2), "no run under way is stopped");
        let later = deadlines.hold(at(2));
        assert_eq!(
            sent(&deadlines),
            (2, 1),
            "the 2s wait ends as the run is stopped"
        );
        let sooner = deadlines.hold(at(1));
        assert_eq!(
            sent(&deadlines),
            (1, 0),
            "the earliest run stopped bounds every wait"
        );
        let unbounded = deadlines.hold(None);
        drop(sooner);
        assert_eq!(sent(&deadlines), (2, 1));
        drop((later, unbounded));
        assert_eq!(sent(&deadlines), (3, 2));
        let shown = format!("{:?}", Retrying::NEVER.within(Some(deadlines)));
        assert!(shown.contains("bounded: true"), "{shown}");
    }

    fn answered(status: u16, headers: &[(&str, &str)]) -> Response {
        Response::new(
            status,
            Headers::received(headers.iter().copied()),
            Vec::new(),
        )
    }

    fn unanswered(kind: UnansweredKind) -> Result<Response, HttpError> {
        Err(HttpError::new(
            kind,
            &SecretText::plain("https://elsewhere.example"),
            "why",
        ))
    }

    fn waited(retry: Retry, sent: u32, answer: &Result<Response, HttpError>) -> Option<Duration> {
        Deciding(retry).decide(sent, answer, &[]).map(Wait::after)
    }

    #[test]
    fn a_failure_that_may_pass_is_waited_on_doubling_each_time() {
        let retry = Retry {
            attempts: 4,
            ..Outbound::RETRY
        };
        for answer in [
            Ok(answered(502, &[])),
            unanswered(UnansweredKind::TimedOut),
            unanswered(UnansweredKind::Unconnected),
            unanswered(UnansweredKind::Broken),
        ] {
            assert_eq!(waited(retry, 0, &answer), Some(Duration::from_secs(1)));
            assert_eq!(waited(retry, 1, &answer), Some(Duration::from_secs(2)));
            assert_eq!(waited(retry, 2, &answer), Some(Duration::from_secs(4)));
            assert_eq!(waited(retry, 3, &answer), None);
        }
    }

    #[test]
    fn a_success_a_lasting_failure_or_a_request_no_client_sends_is_not_sent_again() {
        for answer in [
            Ok(answered(200, &[])),
            Ok(answered(304, &[])),
            Ok(answered(403, &[])),
            Ok(answered(429, &[("x-ratelimit-remaining", "0")])),
            Ok(answered(404, &[("Retry-After", "1")])),
            Ok(answered(501, &[])),
            unanswered(UnansweredKind::Refused),
            unanswered(UnansweredKind::Unsendable),
        ] {
            assert_eq!(waited(Outbound::RETRY, 0, &answer), None, "{answer:?}");
        }
        assert_eq!(waited(Retry::NEVER, 0, &Ok(answered(503, &[]))), None);
    }

    #[test]
    fn an_answer_longer_than_its_request_reads_is_not_sent_again() {
        let busy = |body: Option<Vec<u8>>| {
            Ok(Response {
                most: usize::MAX,
                status: 503,
                headers: Headers::new(),
                body,
            })
        };
        assert_eq!(
            waited(Outbound::RETRY, 1, &busy(Some(Vec::new()))),
            Some(Duration::from_secs(2))
        );
        assert_eq!(waited(Outbound::RETRY, 0, &busy(None)), None);
        assert_eq!(waited(Outbound::RETRY, 2, &busy(Some(Vec::new()))), None);
    }

    #[test]
    fn a_retry_after_is_waited_out_up_to_its_longest() {
        for limited in [403, 429] {
            let asked = Ok(answered(limited, &[("Retry-After", "30")]));
            assert_eq!(
                waited(Outbound::RETRY, 0, &asked),
                Some(Duration::from_secs(30))
            );
        }
        let asked = |after| Ok(answered(503, &[("Retry-After", after)]));
        assert_eq!(
            waited(Outbound::RETRY, 0, &asked("7")),
            Some(Duration::from_secs(7))
        );
        assert_eq!(
            waited(Outbound::RETRY, 1, &asked("60")),
            Some(Duration::from_mins(1))
        );
        assert_eq!(waited(Outbound::RETRY, 0, &asked("61")), None);
    }

    #[test]
    fn a_rate_limit_that_names_only_its_reset_is_not_waited_out() {
        for limited in [403, 429] {
            for reset in ["RateLimit-Reset", "X-RateLimit-Reset-After"] {
                let answer = Ok(answered(
                    limited,
                    &[(reset, "5"), ("x-ratelimit-remaining", "0")],
                ));
                assert_eq!(
                    waited(Outbound::RETRY, 0, &answer),
                    None,
                    "{limited} {reset}"
                );
            }
        }
    }

    #[test]
    fn a_doubled_wait_is_never_longer_than_the_longest_retry_after() {
        let retry = Outbound::retry(
            Outbound::RETRIES_MOST,
            Outbound::RETRY_WAIT_MOST,
            SignedDuration::from_secs(10),
        );
        let failed = Ok(answered(500, &[]));
        assert_eq!(waited(retry, 1, &failed), Some(Duration::from_secs(8)));
        assert_eq!(waited(retry, 2, &failed), Some(Duration::from_secs(10)));
        assert_eq!(waited(retry, 7, &failed), Some(Duration::from_secs(10)));
        let longer_first = Outbound::retry(
            Outbound::RETRIES,
            SignedDuration::from_secs(4),
            SignedDuration::from_secs(2),
        );
        let busy = Ok(answered(503, &[]));
        assert_eq!(waited(longer_first, 0, &busy), Some(Duration::from_secs(2)));
        assert_eq!(waited(longer_first, 1, &busy), Some(Duration::from_secs(2)));
        assert_eq!(waited(longer_first, 2, &busy), None);
    }

    #[derive(Debug)]
    struct Running;

    impl Infer for Running {
        fn infer(
            &self,
            inference: &Inference,
        ) -> impl Future<Output = Result<Answer, Error>> + Send {
            std::future::ready(inference.read(b"{}"))
        }
    }

    #[test]
    fn each_inference_of_a_bound_model_is_counted_and_an_unbound_one_refused() {
        let made = Arc::new(AtomicUsize::new(1));
        let running: Arc<dyn DynInfer + Send> = Arc::new(Running);
        let infer = bound(Ok(running), "ai", &made).unwrap();
        let schema = lunarlight_llm::Schema::new(serde_json::json!({
            "type": "object",
            "properties": {},
            "required": [],
            "additionalProperties": false
        }))
        .unwrap();
        let asked = lunarlight_llm::Api::spin()
            .infer(
                &lunarlight_llm::Ask::new("m", schema, 1)
                    .message(lunarlight_llm::Message::user("asked")),
            )
            .unwrap();
        let answered = pollster::block_on(infer.infer(&asked));
        assert_eq!(
            answered.map(|answer| answer.value().clone()),
            Ok(serde_json::json!({}))
        );
        assert_eq!(made.load(Ordering::Relaxed), 2);
        assert_eq!(
            bound(Err("no AI".to_owned()), "ai", &made).err().as_deref(),
            Some("the model ai is not run here: no AI")
        );
    }
}
