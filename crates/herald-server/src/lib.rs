//! `herald server` (ADR-0002, layer 3): the HTTP endpoint every native
//! driver serves.
//!
//! [`serve`] answers each request through [`herald_flows::answer`] on one
//! task: forge webhooks, commands, herald's ActivityPub actors and their
//! inboxes, and health. The work a request or a command a session carries
//! leaves runs once it is answered, at most [`Limits::jobs`] at once, with
//! as many again waiting. A request is read and verified before its work
//! takes a place; work the queue has no place for is released and answered
//! 503. At most [`Limits::connections`] are held, each for one request whose
//! headers and body are read in time.
//! One round of each kind runs at a time. Sources are polled, threads kept and
//! keys forgotten on the config's schedule. TLS is a reverse proxy's.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::ops::ControlFlow;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::future::OptionFuture;
use futures_util::stream::{FuturesUnordered, StreamExt};
use herald_core::DestinationName;
use herald_core::{media, status};
use herald_flows::{
    Answered, Housekept, Inbound, Job, MergeQueueRead, Round, Running, Serving, Sessions, Stop,
    Swept, Worked, answer, housekeep, merge_round, next_due, poll, refusal, release_due, report,
    round, unplaced, unworked, work,
};
use herald_native::TokioTimer as Waiting;
use herald_ports::{Keyring, Store};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, RETRY_AFTER};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Signer, Verifier};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_socket::WebSockets;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::time::{Instant, Interval, MissedTickBehavior, interval_at, sleep_until};

use crate::sessions::Queued;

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
    /// The most bytes a request's body may hold.
    pub body: usize,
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
    jobs: RefCell<VecDeque<Job>>,
    held: Cell<usize>,
    most: usize,
    queued: Notify,
}

impl Queue {
    fn new(most: usize) -> Self {
        Self {
            jobs: RefCell::new(VecDeque::new()),
            held: Cell::new(0),
            most,
            queued: Notify::new(),
        }
    }

    /// A place for one more piece of work, where the queue has one.
    fn hold(&self) -> Option<Held<'_>> {
        if self.jobs.borrow().len() + self.held.get() >= self.most {
            return None;
        }
        self.held.set(self.held.get() + 1);
        Some(Held(self))
    }

    fn next(&self) -> Option<Job> {
        self.jobs.borrow_mut().pop_front()
    }

    fn left(&self) -> Vec<Job> {
        self.jobs.borrow_mut().drain(..).collect()
    }
}

/// A place held in the queue, given up when it is filled or dropped.
struct Held<'a>(&'a Queue);

impl Held<'_> {
    fn fill(self, job: Job) {
        self.0.jobs.borrow_mut().push_back(job);
        self.0.queued.notify_one();
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.held.set(self.0.held.get().saturating_sub(1));
    }
}

fn replied(status: u16, kind: &'static str, body: Vec<u8>) -> hyper::Response<Full<Bytes>> {
    let mut response = hyper::Response::new(Full::new(Bytes::from(body)));
    *response.status_mut() =
        StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(kind));
    response
}

/// The reply `answered` gives, a refusal's reason said through `rounds`.
fn sent(rounds: &Rounds<'_>, answered: Answered) -> hyper::Response<Full<Bytes>> {
    if let Some(reason) = answered.refused {
        (rounds.heard)(Heard::Refused(reason));
    }
    let mut response = replied(
        answered.reply.status,
        answered.reply.kind,
        answered.reply.body,
    );
    if let Some(after) = answered.reply.retry_after {
        response
            .headers_mut()
            .insert(RETRY_AFTER, HeaderValue::from(after));
    }
    let carried = answered.reply.headers.iter().filter_map(|(name, value)| {
        Some((
            HeaderName::from_bytes(name.as_bytes()).ok()?,
            HeaderValue::from_str(value).ok()?,
        ))
    });
    response.headers_mut().extend(carried);
    response
}

/// The reply to `request` from `peer`, its work left waiting in `queue`: a
/// request that may leave work is answered 503 where the queue has no place
/// for it.
async fn answered<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (request, peer): (hyper::Request<Incoming>, Option<IpAddr>),
    queue: &Queue,
    limits: Limits<'_>,
    rounds: &Rounds<'_>,
) -> Result<hyper::Response<Full<Bytes>>, Infallible>
where
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
{
    let path = match routed(serving, &request, limits, rounds).await {
        ControlFlow::Continue(path) => path,
        ControlFlow::Break(response) => return Ok(response),
    };
    let (parts, body) = request.into_parts();
    let body = match collected(body, limits).await {
        ControlFlow::Continue(body) => body,
        ControlFlow::Break(refused) => return Ok(sent(rounds, refused)),
    };
    let headers = header_pairs(&parts.headers);
    let borrowed: Vec<(&str, &str)> = headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let inbound = Inbound {
        method: parts.method.as_str(),
        path: &path,
        query: parts.uri.query(),
        headers: &borrowed,
        body: &body,
        peer,
    };
    let mut answered = answer(serving, &inbound).await;
    if let Some(job) = answered.job.take() {
        let Some(held) = queue.hold() else {
            return Ok(sent(rounds, unplaced(serving, &job).await));
        };
        held.fill(job);
    }
    Ok(sent(rounds, answered))
}

/// The path herald answers `request` at, or else the reply that ends it:
/// a round the host's timers or a request carrying the round's secret ask
/// for, run, or the refusal of a path outside the host's prefix or of a
/// round asked for without its secret.
async fn routed<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    request: &hyper::Request<Incoming>,
    limits: Limits<'_>,
    rounds: &Rounds<'_>,
) -> ControlFlow<hyper::Response<Full<Bytes>>, String>
where
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    K: Keyring,
{
    let posted = request.method() == Method::POST;
    if let Some(timers) = limits.timers
        && posted
        && let Some(round) = timers.round(request.uri().path())
    {
        rounds.ran(serving, round).await;
        return ControlFlow::Break(replied(
            status::OK,
            media::JSON,
            timers.reply.as_bytes().to_vec(),
        ));
    }
    let path = match limits.timers {
        Some(timers) => match timers.within(request.uri().path()) {
            Some(path) => path.to_owned(),
            None => {
                return ControlFlow::Break(sent(
                    rounds,
                    refusal(status::NOT_FOUND, "its path lies outside the host's prefix"),
                ));
            }
        },
        None => request.uri().path().to_owned(),
    };
    if let Some(round) = herald_flows::under(&serving.config.server.base, &path)
        .and_then(|under| Round::named(request.method().as_str(), under))
    {
        let authorization = request
            .headers()
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok());
        if !Round::allowed(authorization, limits.secret) {
            return ControlFlow::Break(sent(
                rounds,
                refusal(status::UNAUTHORIZED, round::unasked()),
            ));
        }
        rounds.ran(serving, round).await;
        return ControlFlow::Break(replied(
            status::OK,
            media::TEXT,
            round::RAN.as_bytes().to_vec(),
        ));
    }
    ControlFlow::Continue(path)
}

/// The bytes of `body`, read within `limits.read` and `limits.body`, or
/// else the refusal of a body sent too slowly or too large.
async fn collected(body: Incoming, limits: Limits<'_>) -> ControlFlow<Answered, Bytes> {
    let Ok(read) =
        tokio::time::timeout(limits.read, Limited::new(body, limits.body).collect()).await
    else {
        return ControlFlow::Break(refusal(
            status::REQUEST_TIMEOUT,
            "its body was not sent in time",
        ));
    };
    let Ok(collected) = read else {
        return ControlFlow::Break(refusal(
            status::CONTENT_TOO_LARGE,
            format!(
                "its body is larger than [server] body, {} bytes, or could not be read",
                limits.body
            ),
        ));
    };
    ControlFlow::Continue(collected.to_bytes())
}

/// Each header of `headers` written in visible ASCII, as its name and
/// value.
fn header_pairs(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_owned(), value.to_owned()))
        })
        .collect()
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

/// The one request `stream` from `peer` carries, answered, within
/// `limits.held`.
async fn connection<S, C, G, V, H, P, K, T>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (stream, peer): (T, Option<IpAddr>),
    queue: &Queue,
    limits: Limits<'_>,
    rounds: &Rounds<'_>,
) where
    T: AsyncRead + AsyncWrite + Unpin,
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
{
    let service =
        service_fn(move |request| answered(serving, (request, peer), queue, limits, rounds));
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

/// The work running at once: jobs and rounds, each with what it did to say.
type Underway<'a> = FuturesUnordered<Pin<Box<dyn Future<Output = Option<Heard>> + 'a>>>;

/// Every connection `listener` takes answered through `serving`, within
/// `limits`, each thing worth saying handed to `heard`, until `stop`
/// completes. Then no request is taken, the work waiting is released to be
/// delivered again (ADR-0013), and the work running is finished.
pub async fn serve<S, C, G, V, H, P, K, L, So>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    listener: L,
    sockets: &So,
    limits: Limits<'_>,
    heard: &dyn Fn(Heard),
    stop: impl Future<Output = ()>,
) where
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
    if let Ok(address) = listener.address() {
        heard(Heard::Listening(address));
    }
    let rounding = Rounds::new(heard);
    let queue = Queue::new(limits.queue);
    let mut connections = FuturesUnordered::new();
    let mut running: Underway<'_> = FuturesUnordered::new();
    let mut polls = rounds(limits.poll);
    let mut chores = rounds(limits.housekeep);
    let mut sweeps = rounds(Some(limits.keys));
    let mut stop = pin!(stop);
    let queued = Queued {
        queue: &queue,
        heard,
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
                Ok((stream, peer)) => connections.push(connection(serving, (stream, peer), &queue, limits, &rounding)),
                Err(error) => {
                    heard(Heard::Unaccepted(error.to_string()));
                    tokio::time::sleep(limits.accept_pause).await;
                }
            },
            () = queue.queued.notified() => {}
            () = &mut sessions, if held => held = false,
            Some(()) = connections.next(), if !connections.is_empty() => {}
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
    wound_down(serving, &queue, running, heard).await;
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

    use super::{HostTimers, Queue, RUN, named, round, rounds};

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
