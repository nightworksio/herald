//! The sessions a destination holds where it carries commands without
//! posting them to herald (ADR-0016, ADR-0017): Discord's gateway, Slack's
//! Socket Mode and a Matrix sync, held by `herald server` and by the
//! Worker's Durable Object alike. Each takes up a command as it comes,
//! deferring it where Discord waits for that, and hands its work to a
//! [`Taker`]. A session reconnects after a lost connection, waiting longer
//! each time it connects and is not taken up.

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::task::Poll;
use std::time::Duration;

use futures_util::stream::{FuturesUnordered, StreamExt};
use herald_config::HeldSessions;
use herald_core::{Asked, DestinationName, Place, Pressed};
use herald_kinds::{Connect, Effect, Interacted, Replying, Session};
use herald_ports::{Answered as _, Answering as _, Positions, Store};
use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::{Http, HttpError, Response};
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket, WebSockets};
use send_wrapper::SendWrapper;

use crate::command_answers::{
    completed, deferral, press_deferral, replied, unanswerable, unlisted,
};
use crate::room::Room;
use crate::serving::{Job, Serving};

mod greeting;

pub(crate) use greeting::greeted;

/// The shortest a heartbeat's interval is taken to be.
const SHORTEST_BEAT: Duration = Duration::from_secs(1);
/// The nanoseconds in a second, which a jittered wait's seed counts.
const NANOS: u32 = 1_000_000_000;
/// The most bytes of one message a session's socket reads.
const SESSION_MESSAGE_MOST: usize = 64 << 20;

/// The handshake that opens a session's socket at `url`, reading messages
/// of up to [`SESSION_MESSAGE_MOST`] bytes.
fn handshake(url: String) -> Handshake {
    Handshake::new(url).at_most(SESSION_MESSAGE_MOST)
}

/// The socket `handshake` opens through `sockets`, which only the thread
/// that opened it uses: Lunarlight's port boxes a socket that says nothing of
/// another.
async fn opened<So: WebSockets>(
    sockets: &So,
    handshake: Handshake,
) -> Result<SendWrapper<Box<dyn DynWebSocket>>, HttpError> {
    SendWrapper::new(sockets.open(handshake))
        .await
        .map(SendWrapper::new)
}

/// What a session does as it takes commands up: deferring each and handing
/// on its work, and sending completions.
type Taking<'a> = FuturesUnordered<Pin<Box<dyn Future<Output = ()> + Send + 'a>>>;

/// A beat falling due.
type Due<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

/// Where a session hands the work of the commands it takes up, and where it
/// says what it came to.
pub trait Taker: Sync {
    /// A place held for one command's work.
    type Place: Send;

    /// A place for one more command's work, or none where there is no
    /// room for it.
    fn place(&self) -> Option<Self::Place>;

    /// Fills `place` with `job`.
    fn fill(&self, place: Self::Place, job: Job);

    /// Reports what a session of `destination` came to.
    fn report(&self, destination: &DestinationName, said: String);
}

/// How long a session waits before it connects again, doubling each time it
/// is not taken up, up to the longest wait `reconnecting` sets.
struct Backoff {
    now: Duration,
    first: Duration,
    longest: Duration,
    jitter: bool,
}

impl Backoff {
    fn new(reconnecting: &HeldSessions) -> Self {
        let first = reconnecting.first_wait.unsigned_abs();
        Self {
            now: first,
            first,
            longest: reconnecting.longest_wait.unsigned_abs().max(first),
            jitter: reconnecting.jitter,
        }
    }

    /// The wait now: all of it, or with jitter between half of it and all
    /// of it, as far along as `seed` nanoseconds are of a second.
    fn pause(&self, seed: u32) -> Duration {
        if !self.jitter {
            return self.now;
        }
        let half = self.now / 2;
        let along = u128::from(seed.min(NANOS - 1));
        let spread = along * half.as_nanos() / u128::from(NANOS);
        half + Duration::from_nanos(u64::try_from(spread).unwrap_or(u64::MAX))
    }

    async fn wait<T: Timer>(&mut self, timer: &T, clock: &impl Clock) {
        timer.sleep(self.pause(seed(clock))).await;
        self.now = (self.now * 2).min(self.longest);
    }

    fn reset(&mut self) {
        self.now = self.first;
    }
}

/// Where between half of a wait and all of it this one falls, from
/// `clock`'s nanoseconds.
fn seed(clock: &impl Clock) -> u32 {
    clock.now().subsec_nanosecond().unsigned_abs()
}

/// `doing`, done while what `taking` holds goes on.
async fn meanwhile<T>(taking: &mut Taking<'_>, doing: impl Future<Output = T>) -> T {
    let mut doing = pin!(doing);
    poll_fn(|context| {
        if let Poll::Ready(done) = doing.as_mut().poll(context) {
            return Poll::Ready(done);
        }
        while let Poll::Ready(Some(())) = taking.poll_next_unpin(context) {}
        Poll::Pending
    })
    .await
}

/// A socket session's destination, as hearing it needs it.
struct Hearing<'a, 's, H> {
    name: &'a DestinationName,
    interacting: &'s Interacted,
    http: &'s H,
}

/// What a socket session heard first.
enum Heard {
    Received(Result<Received, HttpError>),
    Beat,
}

/// What every session shares: the ports, where its commands' work goes,
/// and what it waits with.
pub struct Sessions<'s, 'a, S, C, G, V, H, P, K, T, Ti> {
    serving: &'s Serving<'a, S, C, G, V, H, P, K>,
    taker: &'s T,
    timer: &'s Ti,
    completing: Room,
}

impl<'s, 'a, S, C, G, V, H, P, K, T, Ti> Sessions<'s, 'a, S, C, G, V, H, P, K, T, Ti>
where
    S: Store,
    C: Clock,
    G: Sync,
    V: Sync,
    H: Http,
    P: Sync,
    K: Sync,
    T: Taker,
    Ti: Timer,
{
    /// The sessions `serving`'s destinations hold, handing their work to
    /// `taker` and waiting with `timer`.
    pub fn new(serving: &'s Serving<'a, S, C, G, V, H, P, K>, taker: &'s T, timer: &'s Ti) -> Self {
        Self {
            serving,
            taker,
            timer,
            completing: Room::new(serving.config.server.completions),
        }
    }

    fn report(&self, destination: &DestinationName, what: impl Into<String>) {
        self.taker.report(destination, what.into());
    }

    /// Takes `asked` up: defers it where its destination waits for that, and
    /// hands on its work, or says it cannot where there is no room for it.
    fn take(
        &self,
        taking: &mut Taking<'s>,
        destination: &DestinationName,
        asked: Asked,
        replying: Replying,
    ) {
        let serving = self.serving;
        let taker = self.taker;
        let destination = destination.clone();
        let Some(place) = self.taker.place() else {
            taking.push(Box::pin(async move {
                let trouble = format!(
                    "{} was not answered: no more is answered at once",
                    asked.command.name()
                );
                let answer = unanswerable(serving.connected, &destination, trouble.clone());
                let now = serving.ports.clock.now();
                let sent =
                    match deferral(serving.connected, &destination, &replying, &asked, now).await {
                        Ok(()) => {
                            replied(serving.connected, &destination, &replying, &answer, now).await
                        }
                        Err(trouble) => Err(trouble),
                    };
                taker.report(
                    &destination,
                    match sent {
                        Ok(()) => trouble,
                        Err(unsent) => {
                            format!("{trouble}, and the asker could not be told: {unsent}")
                        }
                    },
                );
            }));
            return;
        };
        taking.push(Box::pin(async move {
            let now = serving.ports.clock.now();
            if let Err(trouble) =
                deferral(serving.connected, &destination, &replying, &asked, now).await
            {
                taker.report(
                    &destination,
                    format!(
                        "{} was not answered: it could not be deferred: {trouble}",
                        asked.command.name()
                    ),
                );
                return;
            }
            taker.fill(
                place,
                Job::Interact {
                    destination,
                    asked: vec![(asked, replying)],
                },
            );
        }));
    }

    /// Takes up `pressed`, made on `destination`, saying first that it is
    /// being worked, then leaving its work to a place of its own, or
    /// answering that herald could not take it up where none is left.
    fn take_press(
        &self,
        taking: &mut Taking<'s>,
        destination: &DestinationName,
        pressed: Box<Pressed>,
        replying: Replying,
    ) {
        let serving = self.serving;
        let taker = self.taker;
        let destination = destination.clone();
        let place = self.taker.place();
        taking.push(Box::pin(async move {
            let now = serving.ports.clock.now();
            if let Err(trouble) =
                press_deferral(serving.connected, &destination, &replying, now).await
            {
                taker.report(
                    &destination,
                    format!("a press was not answered: it could not be deferred: {trouble}"),
                );
                return;
            }
            let Some(place) = place else {
                let trouble = "a press was not answered: no more is answered at once".to_owned();
                let answer = unanswerable(serving.connected, &destination, trouble.clone());
                let sent = replied(serving.connected, &destination, &replying, &answer, now).await;
                taker.report(
                    &destination,
                    match sent {
                        Ok(()) => trouble,
                        Err(unsent) => {
                            format!("{trouble}, and the presser could not be told: {unsent}")
                        }
                    },
                );
                return;
            };
            taker.fill(place, Job::Press { pressed, replying });
        }));
    }

    /// Every session the destinations hold, opened through `sockets`, until
    /// each stops.
    pub async fn held<So: WebSockets>(&self, sockets: &So) {
        let mut sessions: FuturesUnordered<Pin<Box<dyn Future<Output = ()> + Send + '_>>> =
            FuturesUnordered::new();
        for (name, interacting, http, opening) in self.serving.connected.interactions() {
            if let Some(session) = interacting.session() {
                sessions.push(Box::pin(self.hold(
                    sockets,
                    name,
                    interacting,
                    session,
                    http,
                    opening,
                )));
            }
        }
        while sessions.next().await.is_some() {}
    }

    /// Holds `session` of the destination `name` until it stops,
    /// connecting again after each connection it loses.
    async fn hold<So: WebSockets>(
        &self,
        sockets: &So,
        name: &DestinationName,
        interacting: &'s Interacted,
        mut session: Box<dyn Session + 's>,
        http: &'s H,
        opening: Option<&H>,
    ) {
        let mut backoff = Backoff::new(&self.serving.config.server.sessions);
        let mut taking: Taking<'s> = FuturesUnordered::new();
        let mut kept = self.resumed(name, &mut *session).await;
        loop {
            let url = match session.connect() {
                Connect::Poll(request) => {
                    let polled = match meanwhile(&mut taking, http.answer(request)).await {
                        Ok(response) if response.refuses_credential() => {
                            let reason = refused(&*session, &response);
                            return self.stop(name, reason, &mut taking).await;
                        }
                        answered => answered
                            .map_err(|error| error.to_string())
                            .and_then(|response| session.polled(name, &response)),
                    };
                    match polled {
                        Ok(effects) => {
                            let given = effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    Effect::Asked(..) | Effect::Pressed(..) | Effect::Skipped(_)
                                )
                            });
                            meanwhile(&mut taking, self.keep(name, &*session, &mut kept, given))
                                .await;
                            for effect in effects {
                                self.heed(&mut taking, name, &mut backoff, effect);
                            }
                            continue;
                        }
                        Err(trouble) => Err(trouble),
                    }
                }
                Connect::Socket(url) => Ok(url),
                Connect::Opening(request) => {
                    match meanwhile(&mut taking, opening.unwrap_or(http).answer(request)).await {
                        Ok(response) if response.refuses_credential() => {
                            let reason = refused(&*session, &response);
                            return self.stop(name, reason, &mut taking).await;
                        }
                        answered => answered
                            .map_err(|error| error.to_string())
                            .and_then(|response| session.opened(&response)),
                    }
                }
            };
            let socket = match url {
                Ok(url) => meanwhile(&mut taking, opened(sockets, handshake(url)))
                    .await
                    .map_err(|error| error.to_string()),
                Err(trouble) => Err(trouble),
            };
            match socket {
                Ok(mut socket) => {
                    let heard = Hearing {
                        name,
                        interacting,
                        http,
                    };
                    let stopped = self
                        .heard(
                            &heard,
                            &mut *socket,
                            &mut *session,
                            &mut backoff,
                            &mut taking,
                        )
                        .await;
                    if let Some(reason) = stopped {
                        return self.stop(name, reason, &mut taking).await;
                    }
                }
                Err(trouble) => {
                    self.report(name, format!("{}: {trouble}", session.unreachable()));
                }
            }
            meanwhile(
                &mut taking,
                backoff.wait(self.timer, self.serving.ports.clock),
            )
            .await;
        }
    }

    /// Where the session of `name` stood when the store last kept it, the
    /// session taken up from there, skipping each command given longer ago
    /// than `[server.sessions] stale`; none where the store keeps no
    /// positions or kept none.
    async fn resumed(
        &self,
        name: &DestinationName,
        session: &mut (dyn Session + 's),
    ) -> Option<String> {
        let positions = self.serving.ports.store.positions()?;
        match positions.position(name).await {
            Ok(Some(position)) => {
                let now = self.serving.ports.clock.now();
                let stale = self.serving.config.server.sessions.stale;
                session.resume(
                    position.clone(),
                    now.checked_sub(stale).unwrap_or(Timestamp::MIN),
                );
                Some(position)
            }
            Ok(None) => None,
            Err(error) => {
                self.report(
                    name,
                    format!(
                        "where its session stood could not be read, so it starts afresh: {error}"
                    ),
                );
                None
            }
        }
    }

    /// Keeps where `session` of `name` stands, before the commands it was
    /// `given` are taken up, so a session taken up later neither skips nor
    /// repeats them; where nothing was given and a position is `kept`
    /// already, the store is not written.
    async fn keep(
        &self,
        name: &DestinationName,
        session: &(dyn Session + 's),
        kept: &mut Option<String>,
        given: bool,
    ) {
        let (Some(position), Some(positions)) =
            (session.position(), self.serving.ports.store.positions())
        else {
            return;
        };
        if kept.as_deref() == Some(position) || (kept.is_some() && !given) {
            return;
        }
        match positions.put_position(name, position).await {
            Ok(()) => *kept = Some(position.to_owned()),
            Err(error) => self.report(
                name,
                format!("where its session stands could not be kept: {error}"),
            ),
        }
    }

    /// Takes up what every session of `name` does alike with `effect`: a
    /// command taken up, a command skipped said, or a connection made
    /// starting the waits from the first again.
    fn heed(
        &self,
        taking: &mut Taking<'s>,
        name: &DestinationName,
        backoff: &mut Backoff,
        effect: Effect,
    ) {
        if let Effect::Asked(asked, replying) = effect {
            self.take(taking, name, asked, replying);
        } else if let Effect::Pressed(pressed, replying) = effect {
            self.take_press(taking, name, pressed, replying);
        } else if let Effect::Skipped(reason) = effect {
            self.report(name, reason);
        } else if effect == Effect::Ready {
            backoff.reset();
        }
    }

    /// Stops the session of `name` for `reason`, once what `taking` holds is
    /// done.
    async fn stop(&self, name: &DestinationName, reason: String, taking: &mut Taking<'s>) {
        self.report(name, reason);
        while taking.next().await.is_some() {}
    }

    /// Hears an open socket until it is left: `None` to connect again, or
    /// why the session stops.
    async fn heard<So: WebSocket>(
        &self,
        hearing: &Hearing<'_, 's, H>,
        socket: &mut So,
        session: &mut (dyn Session + 's),
        backoff: &mut Backoff,
        taking: &mut Taking<'s>,
    ) -> Option<String> {
        let mut every: Option<Duration> = None;
        let mut beat: Option<Due<'s>> = None;
        loop {
            let effects = match heard_next(socket, &mut beat, taking).await {
                Heard::Received(received) => match received.unwrap_or(Received::Closed(None)) {
                    Received::Text(text) => session.heard(hearing.name, &text),
                    Received::Closed(code) => session.closed(code),
                    _ => continue,
                },
                Heard::Beat => {
                    beat = every.map(|every| Box::pin(self.timer.sleep(every)) as _);
                    session.beat()
                }
            };
            let mut next = None;
            for effect in effects {
                match effect {
                    Effect::Send(frame) => {
                        if socket.send(frame).await.is_err() {
                            next = Some(None);
                        }
                    }
                    Effect::Acknowledge(frame) => {
                        if socket.send(frame).await.is_err() {
                            next = Some(None);
                            break;
                        }
                    }
                    Effect::Beat(interval) => {
                        let interval = beating(interval);
                        every = Some(interval);
                        beat = Some(Box::pin(self.timer.sleep(interval)));
                    }
                    Effect::Completing {
                        place,
                        typed,
                        replying,
                    } => self.completion(taking, hearing, place, typed, replying),
                    Effect::Reconnect => next = Some(None),
                    Effect::Stop(reason) => next = Some(Some(reason)),
                    effect => self.heed(taking, hearing.name, backoff, effect),
                }
            }
            if let Some(next) = next {
                return next;
            }
        }
    }

    /// Offers the projects announced at `place` that start with `typed`,
    /// where `replying` names, or says it cannot where there is no room.
    fn completion(
        &self,
        taking: &mut Taking<'s>,
        hearing: &Hearing<'_, 's, H>,
        place: Place,
        typed: String,
        replying: Replying,
    ) {
        let Some(completion) = self.completing.place() else {
            self.report(
                hearing.name,
                "a completion was dropped: no more are answered at once",
            );
            return;
        };
        let serving = self.serving;
        let taker = self.taker;
        let name = hearing.name.clone();
        let interacting = hearing.interacting;
        let http = hearing.http;
        taking.push(Box::pin(async move {
            let _completion = completion;
            let projects =
                match completed(serving.config, serving.ports.store, &name, &place, &typed).await {
                    Ok(projects) => projects,
                    Err(error) => {
                        taker.report(&name, unlisted(&error));
                        return;
                    }
                };
            if let Some(request) = interacting.complete(&replying, &projects)
                && let Err(trouble) = http
                    .answer(request)
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(|response| interacting.accepted(&response))
            {
                taker.report(&name, format!("completions could not be sent: {trouble}"));
            }
        }));
    }
}

/// What `socket` hears next, or that `beat` fell due, while what `taking`
/// holds goes on.
async fn heard_next<So: WebSocket>(
    socket: &mut So,
    beat: &mut Option<Due<'_>>,
    taking: &mut Taking<'_>,
) -> Heard {
    let mut receiving = pin!(socket.receive());
    poll_fn(|context| {
        if let Poll::Ready(received) = receiving.as_mut().poll(context) {
            return Poll::Ready(Heard::Received(received));
        }
        if let Some(due) = beat.as_mut()
            && due.as_mut().poll(context).is_ready()
        {
            return Poll::Ready(Heard::Beat);
        }
        while let Poll::Ready(Some(())) = taking.poll_next_unpin(context) {}
        Poll::Pending
    })
    .await
}

/// Why `session` stops where its destination's `response` refuses its
/// credential: asking again with it would be refused again.
fn refused(session: &(dyn Session + '_), response: &Response) -> String {
    format!(
        "{}: {}, so the session stops",
        session.unreachable(),
        greeting::credential_refused(response)
    )
}

/// How often to beat for `every`, Discord's interval: at least
/// [`SHORTEST_BEAT`].
fn beating(every: jiff::SignedDuration) -> Duration {
    Duration::try_from(every)
        .unwrap_or(SHORTEST_BEAT)
        .max(SHORTEST_BEAT)
}

#[cfg(test)]
mod tests {
    use herald_testing::{FakeClock, FakeTimer};

    use super::*;

    fn reconnecting(jitter: bool) -> HeldSessions {
        HeldSessions {
            first_wait: jiff::SignedDuration::from_secs(2),
            longest_wait: jiff::SignedDuration::from_secs(5),
            jitter,
            stale: HeldSessions::STALE,
        }
    }

    #[test]
    fn a_wait_doubles_up_to_the_longest_and_starts_again_once_taken_up() {
        let timer = FakeTimer::default();
        let clock = FakeClock::at("2027-01-15T08:00:00.5Z".parse().unwrap());
        let mut backoff = Backoff::new(&reconnecting(false));
        pollster::block_on(async {
            for _ in 0..3 {
                backoff.wait(&timer, &clock).await;
            }
            backoff.reset();
            backoff.wait(&timer, &clock).await;
        });
        assert_eq!(
            timer.waited(),
            [2, 4, 5, 2].map(Duration::from_secs).to_vec()
        );
    }

    #[test]
    fn a_jittered_wait_falls_between_half_of_it_and_all_of_it() {
        let backoff = Backoff::new(&reconnecting(true));
        assert_eq!(backoff.pause(0), Duration::from_secs(1));
        assert_eq!(backoff.pause(NANOS / 2), Duration::from_millis(1_500));
        assert_eq!(backoff.pause(u32::MAX), Duration::from_nanos(1_999_999_999));
        assert_eq!(
            Backoff::new(&reconnecting(false)).pause(NANOS / 2),
            Duration::from_secs(2)
        );
    }

    #[test]
    fn a_wait_s_seed_is_the_nanoseconds_of_the_clock_s_second() {
        let clock = FakeClock::at("2027-01-15T08:00:00.25Z".parse().unwrap());
        assert_eq!(seed(&clock), 250_000_000);
    }

    #[test]
    fn a_heartbeat_is_at_least_a_second_apart() {
        assert_eq!(
            beating(jiff::SignedDuration::from_millis(10)),
            SHORTEST_BEAT
        );
        assert_eq!(
            beating(jiff::SignedDuration::from_secs(41)),
            Duration::from_secs(41)
        );
        assert_eq!(beating(jiff::SignedDuration::from_secs(-1)), SHORTEST_BEAT);
    }
}
