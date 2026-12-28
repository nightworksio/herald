//! `herald server` (ADR-0002, layer 3): the HTTP endpoint every native
//! driver serves.
//!
//! [`serve`] answers each request through herald's application (ADR-0155) on
//! one task: forge webhooks, commands, herald's ActivityPub actors and their
//! inboxes, and health. The work a request or a command a session carries
//! leaves runs once it is answered, at most [`Limits::jobs`] at once, with
//! as many again waiting. A request is read and verified before its work
//! takes a place; work the queue has no place for is released and answered
//! 503. At most [`Limits::connections`] are held, each for one request whose
//! headers and body are read in time.
//! One round of each kind runs at a time. Sources are polled, threads kept and
//! keys forgotten on the config's schedule. TLS is a reverse proxy's.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::ops::ControlFlow;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::OptionFuture;
use futures_util::stream::{FuturesUnordered, StreamExt};
use herald_app::{Application, Reached};
use herald_compose::Answer;
use herald_core::DestinationName;
use herald_core::{media, status};
use herald_flows::{
    Answered, Housekept, Job, MergeQueueRead, Round, Running, Serving, Sessions, Stop, Swept,
    Worked, answer, housekeep, merge_round, next_due, poll, refusal, release_due, report, round,
    unplaced, unworked, work,
};
use herald_native::TokioTimer as Waiting;
use herald_ports::{Keyring, Store};
use http::Method;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Signer, Verifier};
use lunarlight_http::Http;
use lunarlight_moth::{Peer, RouteError, Unread};
use lunarlight_rand::{Random, SystemRandom};
use lunarlight_secret::Secret;
use lunarlight_socket::WebSockets;
use send_wrapper::SendWrapper;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::{Instant, Interval, MissedTickBehavior, interval_at, sleep_until};

use crate::asks::wanted;
pub use crate::asks::{Ask, Asked, Asks, Work};
use crate::sessions::Queued;

mod asks;
mod sessions;

/// The name the server takes its leases under.
pub(crate) const RUN: &str = "server";

/// The name a job of this server takes its leases under: `server`, then a
/// nonce no other job takes (ADR-0005).
fn named() -> String {
    format!("{RUN}/{}", herald_environment::nonce())
}

/// What the server heard, for its driver to say.
#[derive(Debug)]
pub enum Heard {
    /// It listens at this address.
    Listening(SocketAddr),
    /// A request's work was done.
    Worked(Worked),
    /// A request's work was left undone as the server stopped, and whether
    /// the delivery it came by was released.
    Unworked(Box<Job>, Result<(), String>),
    /// The sources were polled.
    Polled(Vec<Swept>),
    /// The merge queues whose steps the server takes were read and
    /// stepped (ADR-0087).
    Stepped(Vec<MergeQueueRead>),
    /// The threads whose chores fell due were kept.
    Kept(Result<Housekept, Stop>),
    /// A connection could not be taken, and why.
    Unaccepted(String),
    /// A request was refused, and why; its reply named no reason.
    Refused(String),
    /// A session a destination holds said this.
    Session {
        /// The destination.
        destination: DestinationName,
        /// What it said.
        said: String,
    },
}

/// What the server takes on at once, and how often it does its rounds.
#[derive(Debug, Clone, Copy)]
pub struct Limits<'a> {
    /// How many pieces of work run at once.
    pub jobs: usize,
    /// How many pieces of work may wait for a place.
    pub queue: usize,
    /// How many connections are held at once; the next waits to be taken.
    pub connections: usize,
    /// How often sources are polled, where they are.
    pub poll: Option<Duration>,
    /// How often threads are kept, where they are.
    pub housekeep: Option<Duration>,
    /// How often keys read longer ago than this are forgotten.
    pub keys: Duration,
    /// How long a connection may take to send a request's headers, and then
    /// its body.
    pub read: Duration,
    /// How long a connection is held at most, its one request answered.
    pub held: Duration,
    /// How long the server waits before taking connections again after one
    /// could not be taken, so a lack of file descriptors does not spin it.
    pub accept_pause: Duration,
    /// Where a host's own timers ask for rounds, where they do.
    pub timers: Option<HostTimers<'a>>,
    /// The secret a request for a round at `/round/<kind>` under the base
    /// carries; with none, no request runs a round.
    pub secret: Option<&'a Secret<String>>,
}

/// Where a host asks for rounds by posting to herald, as Azure Functions'
/// timer triggers post to their functions, and what it is answered once a
/// round is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostTimers<'a> {
    /// The path a poll is asked for at.
    pub poll: &'static str,
    /// The path housekeeping is asked for at; keys read longest ago are
    /// forgotten with it.
    pub housekeep: &'static str,
    /// What the host is answered, as JSON.
    pub reply: &'static str,
    /// The first segment of every path the host forwards from outside, so
    /// no request from outside reaches the timers' paths.
    pub prefix: &'a str,
}

impl HostTimers<'_> {
    /// The round the host's timer asks for at `path`, where it asks for one.
    fn round(&self, path: &str) -> Option<Round> {
        if path == self.poll {
            Some(Round::Poll)
        } else if path == self.housekeep {
            Some(Round::Housekeep)
        } else {
            None
        }
    }

    /// `path` from outside within [`HostTimers::prefix`], the prefix taken
    /// off; none where it lies outside it.
    fn within<'p>(&self, path: &'p str) -> Option<&'p str> {
        let rest = path.strip_prefix('/')?.strip_prefix(self.prefix)?;
        match rest {
            "" => Some("/"),
            rest if rest.starts_with('/') => Some(rest),
            _ => None,
        }
    }
}

/// Where connections come from.
pub trait Listener {
    /// A connection.
    type Stream: AsyncRead + AsyncWrite + Unpin;

    /// The next connection, and the address it came from where the
    /// listener names one.
    fn take(&self) -> impl Future<Output = io::Result<(Self::Stream, Option<IpAddr>)>>;

    /// Where it listens.
    ///
    /// # Errors
    ///
    /// When the address cannot be read.
    fn address(&self) -> io::Result<SocketAddr>;
}

impl Listener for TcpListener {
    type Stream = TcpStream;

    async fn take(&self) -> io::Result<(TcpStream, Option<IpAddr>)> {
        self.accept()
            .await
            .map(|(stream, peer)| (stream, Some(peer.ip())))
    }

    fn address(&self) -> io::Result<SocketAddr> {
        self.local_addr()
    }
}

/// The work requests left, waiting to run, and the places held for the
/// work of requests still being answered.
struct Queue {
    waiting: Mutex<Waits>,
    most: usize,
    queued: Notify,
}

/// What a queue holds: the work waiting, and how many places are held.
#[derive(Default)]
struct Waits {
    jobs: VecDeque<Job>,
    held: usize,
}

impl Queue {
    fn new(most: usize) -> Self {
        Self {
            waiting: Mutex::default(),
            most,
            queued: Notify::new(),
        }
    }

    fn waits(&self) -> MutexGuard<'_, Waits> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A place for one more piece of work, where the queue has one.
    fn hold(&self) -> Option<Held<'_>> {
        let mut waits = self.waits();
        if waits.jobs.len().saturating_add(waits.held) >= self.most {
            return None;
        }
        waits.held = waits.held.saturating_add(1);
        Some(Held(self))
    }

    fn next(&self) -> Option<Job> {
        self.waits().jobs.pop_front()
    }

    fn left(&self) -> Vec<Job> {
        self.waits().jobs.drain(..).collect()
    }
}

/// A place held in the queue, given up when it is filled or dropped.
struct Held<'a>(&'a Queue);

impl Held<'_> {
    fn fill(self, job: Job) {
        self.0.waits().jobs.push_back(job);
        self.0.queued.notify_one();
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let mut waits = self.0.waits();
        waits.held = waits.held.saturating_sub(1);
    }
}

/// The work an answered request leaves, its place held. It waits in the
/// queue once this is dropped, whatever became of the answer: its delivery is
/// admitted, and nothing else would do the work or release it.
struct Left<'a>(Option<(Held<'a>, Job)>);

impl Drop for Left<'_> {
    fn drop(&mut self) {
        if let Some((held, job)) = self.0.take() {
            held.fill(job);
        }
    }
}

/// A round a host's own timer asked for, and what hears that it ran.
type Timed = (Round, oneshot::Sender<()>);

/// What each connection's request is answered through: herald's
/// application, and where the host's own timers have their rounds run.
struct Answering<'a> {
    app: Application<Asks>,
    timed: mpsc::UnboundedSender<Timed>,
    limits: Limits<'a>,
    heard: &'a dyn Fn(Heard),
}

/// `response`, as hyper sends it.
fn sent(response: http::Response<Vec<u8>>) -> hyper::Response<Full<Bytes>> {
    response.map(|body| Full::new(Bytes::from(body)))
}

/// The reply to `request` from `peer`, a refusal's reason said through
/// `heard`: a round the host's timers ask for, run, the refusal of a path
/// outside the host's prefix, or what herald's application answers.
async fn answered(
    answering: &Answering<'_>,
    (request, peer): (hyper::Request<Incoming>, Option<IpAddr>),
) -> Result<hyper::Response<Full<Bytes>>, Infallible> {
    let (mut parts, body) = request.into_parts();
    let app = &answering.app;
    let reached = match timed(answering, &mut parts).await {
        ControlFlow::Break(answer) => Reached::from(answer),
        ControlFlow::Continue(()) => {
            if let Some(peer) = peer {
                parts.extensions.insert(Peer::new(peer));
            }
            let most = app.most_body();
            match tokio::time::timeout(answering.limits.read, collected(body, most)).await {
                Ok(Some(body)) => app.answer(http::Request::from_parts(parts, body)).await,
                Ok(None) => {
                    app.unread(http::Request::from_parts(parts, ()), Unread::Broken)
                        .await
                }
                Err(_) => {
                    app.unread(http::Request::from_parts(parts, ()), Unread::Late)
                        .await
                }
            }
        }
    };
    if let Some(reason) = reached.refused {
        (answering.heard)(Heard::Refused(reason));
    }
    Ok(sent(reached.response))
}

/// What ends the request of `parts` before herald's application sees it,
/// where the host's own timers ask for rounds: a round they ask for, run,
/// or the refusal of a path outside the host's prefix, which is taken off
/// any other.
async fn timed(answering: &Answering<'_>, parts: &mut http::request::Parts) -> ControlFlow<Answer> {
    let Some(timers) = answering.limits.timers else {
        return ControlFlow::Continue(());
    };
    if parts.method == Method::POST
        && let Some(round) = timers.round(parts.uri.path())
    {
        let (ran, done) = oneshot::channel();
        drop(answering.timed.send((round, ran)));
        return ControlFlow::Break(match done.await {
            Ok(()) => round::ran_as(media::JSON, timers.reply).into(),
            Err(_) => refusal(
                status::UNAVAILABLE,
                "the server stopped before the round ran",
            )
            .into(),
        });
    }
    let within = timers.within(parts.uri.path()).and_then(|path| {
        let query = parts.uri.query().map(|query| format!("?{query}"));
        format!("{path}{}", query.unwrap_or_default()).parse().ok()
    });
    match within {
        Some(uri) => {
            parts.uri = uri;
            ControlFlow::Continue(())
        }
        None => ControlFlow::Break(
            refusal(status::NOT_FOUND, "its path lies outside the host's prefix").into(),
        ),
    }
}

/// The bytes of `body`, read no further than the frame that takes them past
/// `most`, or none where it broke off.
async fn collected(mut body: Incoming, most: usize) -> Option<Vec<u8>> {
    let mut read = Vec::new();
    while read.len() <= most
        && let Some(frame) = body.frame().await
    {
        if let Ok(data) = frame.ok()?.into_data() {
            read.extend_from_slice(&data);
        }
    }
    Some(read)
}

/// What the server's task answers `ask`, given up where its connection is
/// gone. The work it leaves waits in `queue` once the connection has its
/// answer, so no work is done before its request is answered.
async fn taken<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    ask: Ask,
    queue: &Queue,
    limits: Limits<'_>,
    rounds: &Rounds<'_>,
) where
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
{
    let Ask {
        work,
        mut answer,
        taken,
    } = ask;
    let done = done(serving, work, queue, limits, rounds);
    let Some((answered, left)) = wanted(&mut answer, done).await else {
        return;
    };
    if answer.send(answered.into()).is_ok() {
        let _ = taken.await;
    }
    drop(left);
}

/// The answer to `work`, and the work a request leaves, its place in `queue`
/// held: a request that may leave work is answered 503 where the queue has no
/// place for it, and a round asked for without its secret is refused.
async fn done<'q, S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    work: Work,
    queue: &'q Queue,
    limits: Limits<'_>,
    rounds: &Rounds<'_>,
) -> (Answered, Option<Left<'q>>)
where
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
{
    match work {
        Work::Request(asked) => {
            asked
                .through(async |by, inbound| {
                    let mut answered = answer(serving, by, inbound).await;
                    let Some(job) = answered.job.take() else {
                        return (answered, None);
                    };
                    match queue.hold() {
                        Some(held) => (answered, Some(Left(Some((held, job))))),
                        None => (unplaced(serving, &job).await, None),
                    }
                })
                .await
        }
        Work::Round(_, authorization)
            if !Round::allowed(authorization.as_deref(), limits.secret) =>
        {
            (refusal(status::UNAUTHORIZED, round::unasked()), None)
        }
        Work::Round(round, _) => {
            rounds.ran(serving, round).await;
            (round::ran(), None)
        }
    }
}

/// The round a host's own timer asked for run, and the timer told, given up
/// where the timer's connection is gone.
async fn timed_round<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (round, mut ran): Timed,
    rounds: &Rounds<'_>,
) where
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    K: Keyring,
{
    if wanted(&mut ran, rounds.ran(serving, round)).await.is_some() {
        let _ = ran.send(());
    }
}

/// Which rounds are running, so that one of each kind runs at a time, and
/// where what they did is said.
struct Rounds<'a> {
    polling: AtomicBool,
    merging: AtomicBool,
    keeping: AtomicBool,
    sweeping: AtomicBool,
    heard: &'a dyn Fn(Heard),
}

/// `round` done, where no round `running` marks is.
async fn once(running: &AtomicBool, round: impl Future<Output = Option<Heard>>) -> Option<Heard> {
    let _running = Running::start(running)?;
    round.await
}

impl<'a> Rounds<'a> {
    /// No round running yet, what each does said through `heard`.
    fn new(heard: &'a dyn Fn(Heard)) -> Self {
        Self {
            polling: AtomicBool::new(false),
            merging: AtomicBool::new(false),
            keeping: AtomicBool::new(false),
            sweeping: AtomicBool::new(false),
            heard,
        }
    }

    /// A poll, where none is running, and then a merge round, where the
    /// server takes any merge queue's steps.
    async fn polled<S: Store, C: Clock, G: Signer + Sealer + Random, V: Verifier, H: Http, P, K>(
        &self,
        serving: &Serving<'_, S, C, G, V, H, P, K>,
    ) -> Option<Heard> {
        let swept = once(&self.polling, async {
            let flow = (serving.config, serving.connected, serving.ports);
            Some(Heard::Polled(
                poll(flow.0, flow.1, flow.2, serving.verifier, &named()).await,
            ))
        })
        .await?;
        if serving.merging.is_none() {
            return Some(swept);
        }
        (self.heard)(swept);
        self.merged(serving).await
    }

    /// A merge round, where none is running: the steps of each merge queue
    /// the server takes in its rounds (ADR-0087).
    async fn merged<S: Store, C: Clock, G: Signer + Sealer + Random, V, H: Http, P, K>(
        &self,
        serving: &Serving<'_, S, C, G, V, H, P, K>,
    ) -> Option<Heard> {
        let handing = serving.merging?;
        once(&self.merging, async {
            let flow = (serving.config, serving.connected, serving.ports);
            Some(Heard::Stepped(merge_round(flow, Some(handing), true).await))
        })
        .await
    }

    /// Every held record due now released, where no poll is running: what
    /// the server does when it wakes at the earliest due (ADR-0096).
    async fn released<S: Store, C: Clock, G: Signer + Random, V, H: Http, P, K>(
        &self,
        serving: &Serving<'_, S, C, G, V, H, P, K>,
    ) -> Option<Heard> {
        once(&self.polling, async {
            Some(Heard::Polled(
                release_due(serving.config, serving.connected, serving.ports, &named()).await,
            ))
        })
        .await
    }

    /// Every report due announced, where no poll is running (ADR-0055).
    async fn reported<S: Store, C: Clock, G: Signer + Sealer + Random, V, H: Http, P, K>(
        &self,
        serving: &Serving<'_, S, C, G, V, H, P, K>,
    ) -> Option<Heard> {
        once(&self.polling, async {
            Some(Heard::Polled(
                report(serving.config, serving.connected, serving.ports, &named()).await,
            ))
        })
        .await
    }

    /// Housekeeping, the keys read longest ago forgotten first, where none
    /// is running.
    async fn kept<S: Store, C: Clock, G, V, H: Http, P, K: Keyring>(
        &self,
        serving: &Serving<'_, S, C, G, V, H, P, K>,
    ) -> Option<Heard> {
        let ports = serving.ports;
        once(&self.keeping, async {
            Some(Heard::Kept(
                housekeep(
                    serving.connected,
                    ports.store,
                    ports.clock,
                    serving.keys,
                    (
                        &serving.config.retention,
                        serving.config.federation.keep_audit,
                    ),
                )
                .await,
            ))
        })
        .await
    }

    /// The keys read longest ago forgotten, where no sweep is running.
    async fn swept<S, C: Clock, G, V, H, P, K: Keyring>(
        &self,
        serving: &Serving<'_, S, C, G, V, H, P, K>,
    ) -> Option<Heard> {
        once(&self.sweeping, async {
            serving
                .keys
                .sweep(serving.ports.clock.now())
                .await
                .err()
                .map(|error| Heard::Kept(Err(Stop::Store(error.to_string()))))
        })
        .await
    }

    /// `round` done, where none of its kind is running, and what it did
    /// said.
    async fn ran<
        S: Store,
        C: Clock,
        G: Signer + Sealer + Random,
        V: Verifier,
        H: Http,
        P,
        K: Keyring,
    >(
        &self,
        serving: &Serving<'_, S, C, G, V, H, P, K>,
        round: Round,
    ) {
        let done = match round {
            Round::Poll => self.polled(serving).await,
            Round::Report => self.reported(serving).await,
            Round::Merge => self.merged(serving).await,
            Round::Housekeep => self.kept(serving).await,
        };
        if let Some(heard) = done {
            (self.heard)(heard);
        }
    }
}

/// The one request `stream` from `peer` carries, answered as `answering`
/// answers it, within its limits.
async fn connection<T: AsyncRead + AsyncWrite + Unpin>(
    answering: &Answering<'_>,
    (stream, peer): (T, Option<IpAddr>),
) {
    let limits = answering.limits;
    let service = service_fn(move |request| answered(answering, (request, peer)));
    let served = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(limits.read)
        .keep_alive(false)
        .serve_connection(TokioIo::new(stream), service);
    let _ = tokio::time::timeout(limits.held, served).await;
}

/// A round every `period`, the first a period from now.
fn rounds(period: Option<Duration>) -> Option<Interval> {
    period.filter(|period| !period.is_zero()).map(|period| {
        let mut rounds = interval_at(Instant::now() + period, period);
        rounds.set_missed_tick_behavior(MissedTickBehavior::Delay);
        rounds
    })
}

/// A read of when the next held record falls due.
type DueRead<'a> = Option<Pin<Box<dyn Future<Output = Option<jiff::Timestamp>> + 'a>>>;

/// The instant the server's clock, reading `now`, reaches `due`.
fn instant_of(due: jiff::Timestamp, now: jiff::Timestamp) -> Instant {
    let after = due.duration_since(now);
    Instant::now() + Duration::try_from(after).unwrap_or_default()
}

/// The next of `rounds`, or never where there are none.
async fn round(rounds: &mut Option<Interval>) {
    match rounds {
        Some(rounds) => {
            rounds.tick().await;
        }
        None => std::future::pending().await,
    }
}

/// What is being answered at once: requests and rounds asked for.
type Answers<'a> = FuturesUnordered<Pin<Box<dyn Future<Output = ()> + 'a>>>;

/// The work running at once: jobs and rounds, each with what it did to say.
type Underway<'a> = FuturesUnordered<Pin<Box<dyn Future<Output = Option<Heard>> + 'a>>>;

/// Every connection `listener` takes answered through `serving`, within
/// `limits`, each thing worth saying handed to `heard`, until `stop`
/// completes. Then no request is taken, the work waiting is released to be
/// delivered again (ADR-0013), and the work running is finished.
///
/// # Errors
///
/// Where `[server] base` is no path routes lie under.
pub async fn serve<S, C, G, V, H, P, K, L, So>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    listener: L,
    sockets: &So,
    limits: Limits<'_>,
    heard: &dyn Fn(Heard),
    stop: impl Future<Output = ()>,
) -> Result<(), RouteError>
where
    L: Listener,
    So: WebSockets,
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
{
    let (asks, mut asked) = Asks::new();
    let (timed, mut timers) = mpsc::unbounded_channel::<Timed>();
    let answering = Answering {
        app: Application::new(serving.config, asks, serving.served.is_some(), SystemRandom)?,
        timed,
        limits,
        heard,
    };
    if let Ok(address) = listener.address() {
        heard(Heard::Listening(address));
    }
    let rounding = Rounds::new(heard);
    let queue = Queue::new(limits.queue);
    let mut connections = FuturesUnordered::new();
    let mut answers: Answers<'_> = FuturesUnordered::new();
    let mut running: Underway<'_> = FuturesUnordered::new();
    let mut polls = rounds(limits.poll);
    let mut chores = rounds(limits.housekeep);
    let mut sweeps = rounds(Some(limits.keys));
    let mut stop = pin!(stop);
    let queued = Queued {
        queue: &queue,
        heard: SendWrapper::new(heard),
    };
    let holding = Sessions::new(serving, &queued, &Waiting);
    let mut sessions = pin!(holding.held(sockets));
    let mut held = true;
    let mut due: Option<Instant> = None;
    let mut reading: DueRead<'_> = Some(Box::pin(next_due(serving.ports)));
    loop {
        tokio::task::coop::consume_budget().await;
        started(serving, &queue, &mut running, limits.jobs);
        tokio::select! {
            () = &mut stop => break,
            accepted = listener.take(), if connections.len() < limits.connections => match accepted {
                Ok((stream, peer)) => connections.push(connection(&answering, (stream, peer))),
                Err(error) => {
                    heard(Heard::Unaccepted(error.to_string()));
                    tokio::time::sleep(limits.accept_pause).await;
                }
            },
            () = queue.queued.notified() => {}
            () = &mut sessions, if held => held = false,
            Some(()) = connections.next(), if !connections.is_empty() => {}
            Some(ask) = asked.recv() => answers.push(Box::pin(taken(serving, ask, &queue, limits, &rounding))),
            Some((round, ran)) = timers.recv() => answers.push(Box::pin(timed_round(serving, (round, ran), &rounding))),
            Some(()) = answers.next(), if !answers.is_empty() => {}
            Some(done) = running.next(), if !running.is_empty() => {
                if let Some(said) = done {
                    heard(said);
                }
                reading = Some(Box::pin(next_due(serving.ports)));
            }
            Some(next) = OptionFuture::from(reading.as_mut()), if reading.is_some() => {
                reading = None;
                due = next.map(|next| instant_of(next, serving.ports.clock.now()));
            }
            () = sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() && !rounding.polling.load(Ordering::Acquire) => {
                due = None;
                running.push(Box::pin(rounding.released(serving)));
            }
            () = round(&mut polls), if !rounding.polling.load(Ordering::Acquire) => {
                running.push(Box::pin(rounding.polled(serving)));
            }
            () = round(&mut chores), if !rounding.keeping.load(Ordering::Acquire) => {
                running.push(Box::pin(rounding.kept(serving)));
            }
            () = round(&mut sweeps), if !rounding.sweeping.load(Ordering::Acquire) => {
                running.push(Box::pin(rounding.swept(serving)));
            }
        }
    }
    drop(connections);
    drop(answers);
    wound_down(serving, &queue, running, heard).await;
    Ok(())
}

/// The work waiting in `queue` started, while fewer than `jobs` run.
fn started<'a, S: Store, C: Clock, G: Signer + Sealer + Random, V: Verifier, H: Http, P, K>(
    serving: &'a Serving<'_, S, C, G, V, H, P, K>,
    queue: &Queue,
    running: &mut Underway<'a>,
    jobs: usize,
) {
    while running.len() < jobs {
        let Some(job) = queue.next() else {
            break;
        };
        running.push(Box::pin(async move {
            Some(Heard::Worked(work(serving, job, &named()).await))
        }));
    }
}

/// The work waiting in `queue` released to be delivered again (ADR-0013),
/// and the work `running` finished, what each did handed to `heard`.
async fn wound_down<S: Store, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    queue: &Queue,
    mut running: Underway<'_>,
    heard: &dyn Fn(Heard),
) {
    for job in queue.left() {
        let released = unworked(serving, &job).await;
        heard(Heard::Unworked(Box::new(job), released));
    }
    while let Some(done) = running.next().await {
        if let Some(said) = done {
            heard(said);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use futures_util::FutureExt as _;
    use herald_flows::{Job, Verified};

    use super::{HostTimers, Left, Queue, RUN, named, round, rounds};

    fn job(body: &[u8]) -> Job {
        Job::Follow {
            verified: Verified {
                delivery: None,
                signer: None,
            },
            body: body.to_vec(),
        }
    }

    #[test]
    fn a_path_from_outside_lies_within_the_prefix_or_nowhere() {
        let timers = HostTimers {
            poll: "/poll",
            housekeep: "/housekeep",
            reply: "{}",
            prefix: "api",
        };
        assert_eq!(timers.within("/api"), Some("/"));
        assert_eq!(timers.within("/api/healthz"), Some("/healthz"));
        assert_eq!(timers.within("/apis/healthz"), None);
        assert_eq!(timers.within("api/healthz"), None);
        assert_eq!(timers.within("/other/healthz"), None);
    }

    #[test]
    fn a_place_held_counts_until_it_is_filled_or_given_up() {
        let queue = Queue::new(2);
        let first = queue.hold().unwrap();
        let second = queue.hold().unwrap();
        assert!(queue.hold().is_none());
        drop(second);
        let third = queue.hold().unwrap();
        assert!(queue.hold().is_none());
        first.fill(job(b"1"));
        assert!(queue.hold().is_none());
        third.fill(job(b"2"));
        assert!(queue.hold().is_none());
        assert_eq!(queue.next(), Some(job(b"1")));
        let fourth = queue.hold().unwrap();
        assert!(queue.hold().is_none());
        drop(fourth);
        assert_eq!(queue.left(), vec![job(b"2")]);
        assert_eq!(queue.next(), None);
        assert!(queue.hold().is_some());
    }

    #[test]
    fn each_job_takes_its_leases_under_the_server_s_name_and_a_nonce_of_its_own() {
        let first = named();
        assert!(first.starts_with(&format!("{RUN}/")), "{first}");
        assert_ne!(named(), first);
    }

    #[test]
    fn work_left_by_an_answer_keeps_its_place_and_waits_once_it_is_dropped() {
        let queue = Queue::new(1);
        let left = Left(queue.hold().map(|held| (held, job(b"1"))));
        assert!(queue.hold().is_none());
        assert_eq!(queue.next(), None);
        drop(left);
        assert_eq!(queue.next(), Some(job(b"1")));
        assert!(queue.hold().is_some());
    }

    #[test]
    fn a_queue_with_no_places_holds_none() {
        assert!(Queue::new(0).hold().is_none());
    }

    #[test]
    fn no_period_or_a_zero_one_has_no_rounds() {
        assert!(rounds(None).is_none());
        assert!(rounds(Some(Duration::ZERO)).is_none());
    }

    #[test]
    fn without_rounds_a_round_never_comes() {
        assert!(round(&mut None).now_or_never().is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn the_first_round_comes_a_period_from_now_and_each_next_a_period_after() {
        let period = Duration::from_secs(60);
        let short = Duration::from_secs(59);
        let mut every = rounds(Some(period));
        assert!(every.is_some());
        assert!(round(&mut every).now_or_never().is_none());
        tokio::time::advance(short).await;
        assert!(round(&mut every).now_or_never().is_none());
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(round(&mut every).now_or_never().is_some());
        assert!(round(&mut every).now_or_never().is_none());
        tokio::time::advance(period).await;
        assert!(round(&mut every).now_or_never().is_some());
    }
}
