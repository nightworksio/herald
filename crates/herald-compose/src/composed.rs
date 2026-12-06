use std::future::Future;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use herald_config::{Config, Uses, Work};
use herald_core::{Board, Printed, RouteId, RunKind, status};
use herald_flows::{
    Admission, Budget, Connected, Entries, Handing, Housekept, Inbound, Job, Keys, Missed,
    Orphaned, Place, Ports, Presses, Publishing, Recorded, RefusalCounts, Requests, Room, Round,
    Running, Serving, Sessions, Stop, Swept, Taker, Wake, Worked, answer, entries_kept,
    housekeep_announcing, orphans, orphans_cleared, poll_heard, prepare, publish, queue, refusal,
    report, stood, unplaced, work,
};
use herald_kinds::{GITHUB_REPOSITORY, Opened};
use herald_ports::{
    Base, Clock as _, Heard, Kept, Keyring, Outbound, Scrubber, Sockets, Store, Streams, Timer,
};
use herald_records::{Dialect, Memory, MemoryKeyring, RecordStore};
use jiff::{SignedDuration, Timestamp};

use crate::ASKS_MODELS;
use crate::answer::{Answer, Left};
use crate::capped::Capped;
use crate::counted::{Counted, Deadlines, Retrying, binding};
use crate::host::Host;
use crate::hosting::Hosting;
use crate::log::Log;
use crate::records::{OpenedRecords, Opener, Served, reached};

mod merging;
mod rerunning;
mod stepping;

/// The variable that bounds a request's whole time, in milliseconds, in
/// place of the config's `[http] total`.
const TIMEOUT_MS: &str = "HERALD_TIMEOUT_MS";

/// herald composed on a host: the config, the store it names, and every
/// route, source and destination connected, ready to answer requests, do
/// the work they leave, and run each scheduled round.
pub struct Composed<'o, H: Host + 'o> {
    host: Arc<H>,
    config: Config,
    records: OpenedRecords<'o>,
    served: Option<(H::Sql, Dialect)>,
    connected: Connected<Counted<H::Http>>,
    public: Capped<Counted<H::Http>>,
    streams: Box<dyn Streams + Send>,
    made: Arc<AtomicUsize>,
    deadlines: Deadlines,
    log: Log,
    traced: Heard,
    after: Option<SignedDuration>,
    requests: Option<NonZeroUsize>,
    memory: MemoryKeyring,
    room: Room,
    polling: AtomicBool,
    merging: AtomicBool,
    housekeeping: AtomicBool,
    hosting: Option<Hosting>,
    run: String,
    kind: Option<RunKind>,
    missed: Missed,
    refusing: RefusalCounts,
}

/// Where a composed herald keeps its records.
#[derive(Clone, Copy)]
enum Keeping {
    /// In the store the config names, of a kind `hosting` keeps records in.
    Stored(Hosting),
    /// In memory, for a run that keeps no record.
    Remembered,
}

impl Keeping {
    /// The run that `uses` the config is kept as in the activity record:
    /// none where it keeps no record (ADR-0099).
    const fn run(self, uses: Uses) -> Option<RunKind> {
        match self {
            Self::Stored(_) => Some(match uses {
                Uses::Announces => RunKind::Announce,
                Uses::Polls => RunKind::Poll,
                Uses::Serves => RunKind::Server,
                Uses::Merges => RunKind::Merge,
            }),
            Self::Remembered => None,
        }
    }

    /// The host it keeps records on, where it keeps them in a store.
    const fn hosting(self) -> Option<Hosting> {
        match self {
            Self::Stored(hosting) => Some(hosting),
            Self::Remembered => None,
        }
    }

    /// How long the work `config` leaves may run after its answer, and how
    /// many outbound requests a request may make, each where bounded.
    ///
    /// # Errors
    ///
    /// Where `[server.work]`'s spares leave no room within those bounds, or
    /// a merge queue's waits do not fit the host it keeps records on.
    fn bounds(
        self,
        config: &Config,
    ) -> Result<(Option<SignedDuration>, Option<NonZeroUsize>), String> {
        let work = &config.server.work;
        let hosting = self.hosting();
        let after = work.after.or(hosting.and_then(Hosting::after));
        let requests = work.requests.or(hosting.and_then(Hosting::requests));
        spared(work, after, requests)?;
        if let Some(hosting) = hosting {
            stepping::fits(config, hosting, after)?;
        }
        Ok((after, requests))
    }
}

impl<'o, H: Host + 'o> Composed<'o, H>
where
    H: Send,
    H::Http: Send + 'static,
    H::Clock: Send + 'static,
    H::Sql: 'static,
    H::Kv: 'static,
{
    /// `config`, as the host `hosting` describes reads it, composed on
    /// `host`, keeping its records in a store of a kind it keeps records in,
    /// its own where `[layers.<host>]` names one, reading the secrets
    /// a run that `uses` the config reads, and taking leases under the run
    /// name `run`.
    ///
    /// # Errors
    ///
    /// Where the store, a secret or a base URL cannot be reached, saying why.
    pub async fn new(
        host: H,
        config: Config,
        hosting: Hosting,
        uses: Uses,
        run: impl Into<String>,
    ) -> Result<Self, String> {
        let config = config.on(hosting.name());
        Self::kept(host, config, uses, run.into(), Keeping::Stored(hosting)).await
    }

    /// `config` composed on `host` as [`Composed::new`] composes it, its
    /// records kept in memory for a run that keeps no record.
    ///
    /// # Errors
    ///
    /// Where a secret or a base URL cannot be reached, saying why.
    pub async fn dry(
        host: H,
        config: Config,
        uses: Uses,
        run: impl Into<String>,
    ) -> Result<Self, String> {
        Self::kept(host, config, uses, run.into(), Keeping::Remembered).await
    }

    async fn kept(
        host: H,
        config: Config,
        uses: Uses,
        run: String,
        keeping: Keeping,
    ) -> Result<Self, String> {
        let (config, unfilled) = config.filled()?;
        let host = Arc::new(host);
        let made = Arc::new(AtomicUsize::new(0));
        let outbound = config.http.clone().timed(host.var(TIMEOUT_MS).as_deref());
        let (after, requests) = keeping.bounds(&config)?;
        let scrubber = host
            .scrubber()
            .unwrap_or_else(|| config.log.scrubber().timed(host.clock().clone()));
        let (log, traced) = logged(&*host, &config, scrubber.clone())?;
        let deadlines = Deadlines::new(host.clock().clone());
        let secrets = Kept::new(host.secrets(), &scrubber);
        let prepared = prepare(&config, &secrets, host.signer(), uses)
            .await
            .map_err(|error| error.to_string())?
            .asking(ASKS_MODELS)
            .in_repository(host.var(GITHUB_REPOSITORY).as_deref());
        let kind = keeping.run(uses);
        let missed = host.missed().unwrap_or_default();
        let log = log.missing(missed.clone()).unfilled(unfilled);
        let records = match keeping {
            Keeping::Stored(hosting) => {
                let opener = Opener::new(
                    Arc::clone(&host),
                    outbound.clone(),
                    Arc::clone(&made),
                    scrubber.clone(),
                )
                .hearing(traced.clone())
                .bounded(deadlines.clone())
                .minting(config.github_apps.clone());
                let opener = match config.store.fronted() {
                    Some(fronted) if hosting.fronted() => opener.fronted(
                        config
                            .server
                            .url
                            .as_deref()
                            .ok_or_else(|| unaddressed(config.store.kind()))?,
                        fronted.token,
                    ),
                    _ => opener,
                };
                reached(
                    Arc::new(opener),
                    (&config.store, &config.store_key()),
                    (config.attempts, log.heard()),
                    &hosting.stores(),
                )
                .await?
            }
            Keeping::Remembered => {
                OpenedRecords::new(Opened::Kept(Box::new(RecordStore::new(Memory::default()))))
            }
        };
        let served = served_store(&*host, &config, keeping, uses).await?;
        let counted = |http, within: &Outbound| {
            Counted::scrubbed(http, Arc::clone(&made), scrubber.clone())
                .hearing(traced.clone())
                .retrying(Retrying::of(&*host, within).within(Some(deadlines.clone())))
        };
        let connected = prepared
            .connect(|base| {
                host.connect(base, &outbound)
                    .map(|http| counted(http, &outbound))
            })?
            .bind(binding(&*host, &made))?
            .hearing(log.heard().clone());
        let public_outbound = outbound.public();
        let public = Capped::new(
            counted(
                host.connect(Base::Public, &public_outbound)?,
                &public_outbound,
            ),
            config.server.fetches,
        );
        let streams = host.streams(&outbound)?;
        let memory = MemoryKeyring::new(config.server.keys_most);
        let room = Room::new(config.server.jobs);
        Ok(Self {
            host,
            config,
            records,
            served,
            connected,
            public,
            streams,
            made,
            deadlines,
            log,
            traced,
            after,
            requests,
            memory,
            room,
            polling: AtomicBool::new(false),
            merging: AtomicBool::new(false),
            housekeeping: AtomicBool::new(false),
            hosting: keeping.hosting(),
            run,
            kind,
            missed,
            refusing: RefusalCounts::default(),
        })
    }
}

/// That what `work` spares leaves room for a send in the `after` the work
/// may run after its answer and in the `requests` a request may make.
///
/// # Errors
///
/// Where `spare` or `spare_requests` leaves no room for a send.
fn spared(
    work: &Work,
    after: Option<SignedDuration>,
    requests: Option<NonZeroUsize>,
) -> Result<(), String> {
    if let Some(after) = after
        && after <= work.spare
    {
        return Err(format!(
            "[server.work] spare, {:#}, leaves no time for a send in the {after:#} the work may run after its answer; make it shorter",
            work.spare
        ));
    }
    if let Some(most) = requests
        && most.get() <= work.spare_requests
    {
        return Err(format!(
            "[server.work] spare_requests, {}, leaves no room for a send in the {most} outbound requests a request may make; make it fewer",
            work.spare_requests
        ));
    }
    Ok(())
}

/// Why a run on a layer reaching a store a Worker keeps through its store
/// endpoint cannot open the `kind` store (ADR-0119).
fn unaddressed(kind: &str) -> String {
    format!(
        "the {kind} store a Worker keeps is reached at the Worker's store endpoint under [server] url, which is not set; set it to the Worker's address"
    )
}

/// The database a Worker run that `uses` the config serves at its store
/// endpoint, a D1 database or a Durable Object's storage, both speaking
/// SQLite: the one `config`'s `[store]` names, where the Worker keeps it
/// itself, as `keeping` says, and `[store] tokens` holds a token
/// (ADR-0119).
async fn served_store<H: Host>(
    host: &H,
    config: &Config,
    keeping: Keeping,
    uses: Uses,
) -> Result<Option<(H::Sql, Dialect)>, String> {
    let (Keeping::Stored(hosting), Some(fronted)) = (keeping, config.store.fronted()) else {
        return Ok(None);
    };
    if uses != Uses::Serves || hosting.fronted() || fronted.tokens.is_empty() {
        return Ok(None);
    }
    Ok(Some((host.sql(fronted.at).await?, Dialect::Sqlite)))
}

/// The log `config` sets on `host`, each line scrubbed by `scrubber`, and
/// what hears each request herald's connections send: the log's own where
/// the host hears none of its own, and else one that hears nothing, as the
/// host's is the log's (ADR-0089).
///
/// # Errors
///
/// Where a variable names no level or format.
fn logged<H: Host>(host: &H, config: &Config, scrubber: Scrubber) -> Result<(Log, Heard), String>
where
    H::Clock: Send + 'static,
{
    let log = Log::of(
        &config.log,
        |name| host.var(name),
        scrubber,
        host.clock().clone(),
    )?;
    Ok(if let Some(heard) = host.heard() {
        (log.hearing(heard), Heard::DEAF)
    } else {
        let traced = log.heard().clone();
        (log, traced)
    })
}

impl<'o, H: Host + 'o> Composed<'o, H> {
    /// The host composed on.
    pub fn host(&self) -> &H {
        &self.host
    }

    /// What opens the connections its destinations name (ADR-0094).
    pub fn streams(&self) -> &dyn Streams {
        &*self.streams
    }

    /// The config composed.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// What its log writes, and what scrubs every line herald writes
    /// (ADR-0089).
    pub const fn log(&self) -> &Log {
        &self.log
    }

    /// What makes a connection reaching one base alone, counted with the
    /// run's other requests.
    pub(crate) fn connecting(&self) -> impl Fn(Base<'_>) -> Result<Counted<H::Http>, String> + '_ {
        let outbound = self
            .config
            .http
            .clone()
            .timed(self.host.var(TIMEOUT_MS).as_deref());
        move |base: Base<'_>| {
            self.host
                .connect(base, &outbound)
                .map(|http| self.counted(http))
        }
    }

    /// The host's secrets, each one read known to the log's scrubber.
    pub(crate) fn secrets(&self) -> Kept<'_, H::Secrets> {
        Kept::new(self.host.secrets(), self.log.scrubber())
    }

    /// `http`, each request it sends counted with the run's others, each
    /// secret it carries known to the log's scrubber, each heard where the
    /// host does not hear its own, and each it may repeat sent again as
    /// `[http]` says (ADR-0125).
    pub(crate) fn counted(&self, http: H::Http) -> Counted<H::Http> {
        Counted::scrubbed(http, Arc::clone(&self.made), self.log.scrubber().clone())
            .hearing(self.traced.clone())
            .retrying(
                Retrying::of(&*self.host, &self.config.http).within(Some(self.deadlines.clone())),
            )
    }

    /// Every route, source and destination, connected.
    pub fn connected(&self) -> &Connected<Counted<H::Http>> {
        &self.connected
    }

    /// Where a run starting now counts its outbound requests from.
    fn started(&self) -> Started {
        Started {
            from: self.made.load(Ordering::Relaxed),
            until: None,
            kind: self.kind,
        }
    }

    /// Where a scheduled round starting now counts its outbound requests
    /// from, its activity entries kept as a round's where herald serves.
    fn round_started(&self) -> Started {
        Started {
            kind: self.kind.map(|kind| match kind {
                RunKind::Server => RunKind::Round,
                kind => kind,
            }),
            ..self.started()
        }
    }

    /// The reply to `inbound`, and the work it leaves, its delivery admitted
    /// as `admission` says; a round it asks for with the round secret is
    /// run.
    pub async fn answer(&self, inbound: &Inbound<'_>, admission: Admission) -> Answer
    where
        H: Send,
    {
        if let Some(round) = Round::named(inbound.method, inbound.path) {
            return self.round(round, inbound.header("authorization")).await;
        }
        if inbound.body.len() > self.config.server.body {
            return refusal(
                status::CONTENT_TOO_LARGE,
                format!(
                    "its body is larger than [server] body, {} bytes",
                    self.config.server.body
                ),
            )
            .into();
        }
        let started = self.started();
        let answering = Answering {
            inbound,
            room: &self.room,
            from: started.from,
        };
        let Some(timer) = self.woken() else {
            return self.through(admission, started, answering).await;
        };
        let answer = self.handed((admission, started), timer, answering).await;
        if self.hosting.map(Hosting::wakes) == Some(Wake::Alarm) {
            return answer.alarmed();
        }
        answer
    }

    /// A place for one more piece of work, where `[server] jobs` leaves one.
    #[must_use]
    pub fn place(&self) -> Option<Place> {
        self.room.place()
    }

    /// The work `left` done, its place given up after: no send starts once
    /// the host's limits leave less than their spare, and the next run
    /// sends what is left.
    pub async fn work(&self, left: Left) -> Worked
    where
        H: Send,
    {
        let Left { job, place, from } = left;
        let started = Started {
            from: from.unwrap_or_else(|| self.made.load(Ordering::Relaxed)),
            until: self.after.map(|after| {
                self.host
                    .clock()
                    .now()
                    .checked_add(after)
                    .unwrap_or(Timestamp::MAX)
            }),
            kind: self.kind,
        };
        let held = self.deadlines.hold(started.until);
        let worked = match self.woken() {
            Some(timer) => {
                self.handed((Admission::Once, started), timer, Working(job))
                    .await
            }
            None => self.through(Admission::Once, started, Working(job)).await,
        };
        drop(held);
        drop(place);
        worked
    }

    /// The board of the view `view`, its sources' open pull requests read
    /// now (ADR-0055), a private or internal repository's rows printed as
    /// `printed` says and its advisories only where the operator asked
    /// (ADR-0067).
    ///
    /// # Errors
    ///
    /// Where the config has no such view, or a source it reads could not
    /// be read.
    pub async fn queue(&self, view: &str, printed: Printed) -> Result<Board, Stop> {
        self.through(Admission::Once, self.started(), Queueing(view, printed))
            .await
    }

    /// Each possibly orphaned part of the living posts of the report
    /// `report`, of the route `route` alone where it names one, by route,
    /// with what the operator names back to clear them; or why there are
    /// none (ADR-0067).
    ///
    /// # Errors
    ///
    /// Where the report holds no such part, or its records cannot be read.
    pub async fn orphans(
        &self,
        report: &str,
        route: Option<&RouteId>,
    ) -> Result<Vec<Orphaned>, String> {
        self.through(Admission::Once, self.started(), Orphans(report, route))
            .await
    }

    /// The possibly orphaned parts of the report `report`'s living post on
    /// the route `route` dropped, as the operator says they were deleted
    /// by hand, where they are still the ones `seen` names (ADR-0067).
    ///
    /// # Errors
    ///
    /// Where the post holds no such part, holds others than `seen` names,
    /// or its records cannot be read or written, saying whether anything
    /// was cleared.
    pub async fn orphans_cleared(
        &self,
        report: &str,
        seen: (&RouteId, &str),
    ) -> Result<Orphaned, String> {
        self.through(Admission::Once, self.started(), Cleared(report, seen))
            .await
    }

    /// Every report whose window began announced, where no poll is
    /// running; none where one is (ADR-0055).
    pub async fn report(&self) -> Vec<Swept> {
        let Some(_running) = Running::start(&self.polling) else {
            return Vec::new();
        };
        self.through(Admission::Once, self.round_started(), Reporting)
            .await
    }

    /// Every source polled, then every report due announced, where no poll
    /// is running; none where one is. No source or event is taken past
    /// `[run] deadline` after the poll starts (ADR-0133).
    pub async fn poll(&self) -> Vec<Swept> {
        self.poll_heard(&|_: &Swept| {}).await
    }

    /// [`Composed::poll`], each sweep heard by `heard` as soon as it is
    /// done (ADR-0133); a failed one once the round is over, with how many
    /// polls of its source in a row failed as kept then (ADR-0125).
    pub async fn poll_heard<F: Fn(&Swept)>(&self, heard: &F) -> Vec<Swept> {
        let Some(_running) = Running::start(&self.polling) else {
            return Vec::new();
        };
        let started = Started {
            until: Some(
                self.host
                    .clock()
                    .now()
                    .checked_add(self.config.run.deadline)
                    .unwrap_or(Timestamp::MAX),
            ),
            ..self.round_started()
        };
        let held = self.deadlines.hold(started.until);
        let swept = self.through(Admission::Once, started, Polling(heard)).await;
        drop(held);
        swept
    }

    /// The static signed log `[federation.pages]` names written where it
    /// is due, once the run's feeds changed (ADR-0060); nothing where the
    /// config names none.
    ///
    /// # Errors
    ///
    /// Where the writing stopped, saying why.
    pub async fn publish(&self) -> Result<Option<Publishing>, Stop> {
        self.through(Admission::Once, self.started(), Logging).await
    }

    /// The store's housekeeping done, and the keys read longest ago
    /// forgotten, where no housekeeping is running; nothing where it is.
    ///
    /// # Errors
    ///
    /// Where housekeeping stopped, saying why.
    pub async fn housekeep(&self) -> Result<Housekept, Stop> {
        let Some(_running) = Running::start(&self.housekeeping) else {
            return Ok(Housekept::default());
        };
        self.through(Admission::Once, self.started(), Housekeeping)
            .await
    }

    /// Every session the destinations hold, opened through `sockets`, each
    /// command's work handed to `taker`, waiting with `timer`, until each
    /// stops.
    pub async fn hold<So: Sockets, T: Taker, Ti: Timer>(
        &self,
        sockets: &So,
        taker: &T,
        timer: &Ti,
    ) {
        let holding = Holding {
            sockets,
            taker,
            timer,
        };
        self.through(Admission::Once, self.started(), holding).await;
    }

    /// `work` done through everything composed.
    pub async fn run<W: Through<H>>(&self, work: W) -> W::Done {
        self.through(Admission::Once, self.started(), work).await
    }

    async fn through<W: Through<H>>(
        &self,
        admission: Admission,
        started: Started,
        work: W,
    ) -> W::Done {
        self.stepping(admission, started, work, None).await
    }

    /// `work` done as [`Composed::through`] does it, the merge queues
    /// whose steps `herald server` takes stepped through `merging` where it
    /// is some.
    async fn stepping<W: Through<H>>(
        &self,
        admission: Admission,
        started: Started,
        work: W,
        merging: Option<&Handing<'_, Counted<H::Http>>>,
    ) -> W::Done {
        let connect = self.connecting();
        let secrets = self.secrets();
        let presses = Presses {
            secrets: &secrets,
            connect: &connect,
        };
        let through = Keying {
            composed: self,
            admission,
            started,
            work,
            merging,
            pressing: self.config.presses().then_some(&presses),
        };
        self.records
            .serve(&self.connected, self.host.signer(), through)
            .await
    }
}

/// What serves on `H`, over the store `S` and the keys in `K`.
pub type ServingOn<'a, H, S, K> = Serving<
    'a,
    S,
    <H as Host>::Clock,
    <H as Host>::Signer,
    <H as Host>::Verifier,
    Counted<<H as Host>::Http>,
    Capped<Counted<<H as Host>::Http>>,
    K,
>;

/// Where a run counts its outbound requests from, and when its host stops
/// it, where it does.
#[derive(Debug, Clone, Copy)]
struct Started {
    from: usize,
    until: Option<Timestamp>,
    kind: Option<RunKind>,
}

/// Work done through a composed herald: over its store, with the keys it
/// checks activities with, its leases taken under a run name of its own.
pub trait Through<H: Host> {
    /// What the work did.
    type Done;

    /// The work done through `serving`, taking leases under `run`.
    fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        run: &str,
    ) -> impl Future<Output = Self::Done>;
}

struct Keying<'c, 'm, H: Host, W> {
    composed: &'c Composed<'c, H>,
    admission: Admission,
    started: Started,
    work: W,
    merging: Option<&'m Handing<'m, Counted<H::Http>>>,
    pressing: Option<&'m Presses<'m, Counted<H::Http>>>,
}

impl<H: Host, W: Through<H>> Served for Keying<'_, '_, H, W> {
    type Done = W::Done;

    async fn over<S: Store + Keyring>(self, store: &S) -> W::Done {
        let composed = self.composed;
        if composed.config.server.keys_in_store() {
            self.with_keyring(store, store).await
        } else {
            self.with_keyring(store, &composed.memory).await
        }
    }
}

impl<H: Host, W: Through<H>> Keying<'_, '_, H, W> {
    /// The work done over `store`, the keys activities are checked with
    /// kept in `keyring`.
    async fn with_keyring<S: Store, K: Keyring>(self, store: &S, keyring: &K) -> W::Done {
        let composed = self.composed;
        let host = &composed.host;
        let work = &composed.config.server.work;
        let entries = Entries::default();
        let ports = Ports {
            store,
            clock: host.clock(),
            signer: host.signer(),
            streams: &*composed.streams,
            budget: Budget {
                until: self.started.until,
                spare: work.spare,
                requests: composed.requests.map(|most| Requests {
                    made: &composed.made,
                    from: self.started.from,
                    most: most.get(),
                    spare: work.spare_requests,
                }),
            },
            recorded: self.started.kind.map(|run| Recorded {
                run,
                entries: &entries,
                missed: &composed.missed,
                refusing: &composed.refusing,
            }),
        };
        let keys = Keys {
            keyring,
            refreshed: composed.config.server.keys_refreshed,
            reread: composed.config.server.keys_reread,
        };
        let serving = Serving {
            config: &composed.config,
            connected: &composed.connected,
            ports: &ports,
            verifier: host.verifier(),
            public: &composed.public,
            keys: &keys,
            webhooks: composed.connected.webhooks(),
            admission: self.admission,
            merging: self.merging,
            pressing: self.pressing,
            served: composed
                .served
                .as_ref()
                .map(|(sql, dialect)| herald_records::Served {
                    sql,
                    dialect: *dialect,
                }),
        };
        let run = format!("{}/{}", composed.run, host.nonce());
        let done = self.work.through(&serving, &run).await;
        entries_kept(&composed.config, &ports).await;
        done
    }
}

struct Answering<'i, 'a> {
    inbound: &'i Inbound<'a>,
    room: &'i Room,
    from: usize,
}

impl<H: Host> Through<H> for Answering<'_, '_> {
    type Done = Answer;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Answer {
        let mut answered = answer(serving, self.inbound).await;
        let Some(job) = answered.job.take() else {
            return answered.into();
        };
        let Some(place) = self.room.place() else {
            return unplaced(serving, &job).await.into();
        };
        Answer {
            left: Some(Left {
                job,
                place,
                from: Some(self.from),
            }),
            ..answered.into()
        }
    }
}

struct Working(Job);

impl<H: Host> Through<H> for Working {
    type Done = Worked;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        run: &str,
    ) -> Worked {
        work(serving, self.0, run).await
    }
}

struct Polling<'h, F>(&'h F);

impl<H: Host, F: Fn(&Swept)> Through<H> for Polling<'_, F> {
    type Done = Vec<Swept>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        run: &str,
    ) -> Vec<Swept> {
        let live = |swept: &Swept| {
            if !swept.outcome.failed() {
                (self.0)(swept);
            }
        };
        let swept = poll_heard(
            (serving.config, serving.connected, serving.ports),
            serving.verifier,
            run,
            &live,
        )
        .await;
        let swept = stood(serving.config, serving.ports, swept).await;
        swept
            .iter()
            .filter(|swept| swept.outcome.failed())
            .for_each(self.0);
        swept
    }
}

struct Logging;

impl<H: Host> Through<H> for Logging {
    type Done = Result<Option<Publishing>, Stop>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Result<Option<Publishing>, Stop> {
        publish(serving.config, serving.connected, serving.ports).await
    }
}

struct Queueing<'v>(&'v str, Printed);

impl<H: Host> Through<H> for Queueing<'_> {
    type Done = Result<Board, Stop>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Result<Board, Stop> {
        queue(
            serving.config,
            serving.connected,
            serving.ports,
            (self.0, self.1),
        )
        .await
    }
}

struct Orphans<'r>(&'r str, Option<&'r RouteId>);

impl<H: Host> Through<H> for Orphans<'_> {
    type Done = Result<Vec<Orphaned>, String>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        orphans(serving.ports.store, self.0, self.1).await
    }
}

struct Cleared<'r>(&'r str, (&'r RouteId, &'r str));

impl<H: Host> Through<H> for Cleared<'_> {
    type Done = Result<Orphaned, String>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        orphans_cleared(serving.ports.store, self.0, self.1).await
    }
}

struct Reporting;

impl<H: Host> Through<H> for Reporting {
    type Done = Vec<Swept>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        run: &str,
    ) -> Vec<Swept> {
        let swept = report(serving.config, serving.connected, serving.ports, run).await;
        stood(serving.config, serving.ports, swept).await
    }
}

struct Holding<'h, So, T, Ti> {
    sockets: &'h So,
    taker: &'h T,
    timer: &'h Ti,
}

impl<H: Host, So: Sockets, T: Taker, Ti: Timer> Through<H> for Holding<'_, So, T, Ti> {
    type Done = ();

    async fn through<S: Store, K: Keyring>(self, serving: &ServingOn<'_, H, S, K>, _: &str) {
        Sessions::new(serving, self.taker, self.timer)
            .held(self.sockets)
            .await;
    }
}

struct Housekeeping;

impl<H: Host> Through<H> for Housekeeping {
    type Done = Result<Housekept, Stop>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        run: &str,
    ) -> Result<Housekept, Stop> {
        housekeep_announcing(
            (serving.config, serving.connected, serving.ports),
            serving.keys,
            run,
        )
        .await
    }
}
