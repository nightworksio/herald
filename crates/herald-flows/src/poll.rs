//! Each source asked for what it has not seen, and each event it finds
//! announced (ADR-0003).

use std::collections::{BTreeMap, BTreeSet};
use std::iter::once;

use futures_util::stream::{self, StreamExt};
use herald_config::Config;
use herald_core::{Cursor, Event, Identity, Polled, Signal, SourceName, fresh_since};
use herald_kinds::{Expand, Poll, Polling, Pull, Unpolled};
use herald_ports::{Cursors, Store, StoreError, Versioned, Waiting, Written};
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::{DynVerifier, Sealer, Signer};
use lunarlight_http::Http;

use crate::announce::{
    Announced, Later, Outcome, Ports, Stop, Within, announced_within, at_once, later_kept,
};
use crate::installations;
use crate::prepare::{Connected, PreparedSource};

/// What polling one source, or one member of an owner source, did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swept {
    /// The source.
    pub source: SourceName,
    /// The member of an owner source polled, by its path, where it is one.
    pub member: Option<String>,
    /// What it did.
    pub outcome: Sweep,
}

/// What polling a source did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sweep {
    /// Nothing changed since the last poll.
    Unchanged,
    /// The source answered.
    Polled {
        /// Whether this was the source's first poll, which announces only
        /// its newest `backfill` (ADR-0003).
        first: bool,
        /// The signals a poll of a source polled before asked for the
        /// first time, whose events it announced only as `backfill` asks
        /// (ADR-0127).
        begun: BTreeSet<Signal>,
        /// Whether a listing it read stopped at the most pages one poll
        /// reads before it reached what the poll before had read
        /// (ADR-0128).
        cut: bool,
        /// How many events the source answered with.
        found: usize,
        /// Each event announced, the oldest first.
        announced: Vec<Fresh>,
        /// What became of the source's cursor.
        cursor: Remembered,
        /// How many events the source's cursor remembers seeing, once
        /// polled.
        remembers: usize,
    },
    /// An owner source was listed, or its listing was unchanged (ADR-0029).
    Listed {
        /// How many members it polls.
        members: usize,
        /// The path of each member that joined.
        joined: Vec<String>,
        /// The path of each member that left.
        left: Vec<String>,
    },
    /// The source could not be polled, for this reason; the next poll asks
    /// again.
    Stopped(Stop),
    /// What the source names was answered as not found, as this says, and
    /// the source waits for it (`missing = "wait"`): never a failed poll;
    /// the next poll reads it again (ADR-0129).
    Missing(String),
    /// An event held back until it was due was announced, or let go
    /// unannounced, as this says (ADR-0032).
    Released {
        /// The event announced, and what every route did with it.
        announced: Vec<Fresh>,
        /// Why it was let go unannounced, where it was.
        withheld: Option<String>,
    },
    /// A release the forge deleted, whose withdrawal a run stopped
    /// part-way, was withdrawn by a round, or stopped again (ADR-0048); or
    /// one another herald's feed withdrew by a tombstone, by the poll that
    /// read it (ADR-0049).
    Withdrawn {
        /// The release.
        identity: Identity,
        /// What its route did.
        announced: Vec<Announced>,
    },
    /// A pull took no new identity of the instance it names, as the source
    /// keeps as many tombstones of its releases as `peer_share` lets it, and
    /// reads that envelope again in a later pull (ADR-0049).
    Refused(String),
    /// A pull passed an envelope of the instance it names over, as its
    /// proof was made further ahead of the round than any may be
    /// (ADR-0049).
    Ahead(String),
    /// A report's window began, and its view was announced (ADR-0055); or
    /// a rule's, and its nudges were (ADR-0056).
    Reported {
        /// The window it reported, or watched.
        window: Identity,
        /// How many open pull requests its view's sources listed.
        pulls: usize,
        /// How many of those its view shows.
        shown: usize,
        /// The report as each route was shown it, and what every route did
        /// with it: every row to a private route, and where `[doctor]
        /// private_to_public` refuses, only the public repositories' rows to
        /// the rest; or each nudge, and what every route did with it.
        announced: Vec<Fresh>,
        /// What became of the report's or rule's cursor, which remembers
        /// the window once every route has it.
        cursor: Remembered,
    },
    /// The installation token the source reads with was minted for the
    /// round but not kept in the store, for this reason; the next run
    /// mints it again (ADR-0041).
    Unkept(String),
    /// A sweep of a round that failed, with how many of its source's polls
    /// in a row failed, this one among them, or why that is not known, and
    /// how many `[run] failing_polls` lets fail before one fails the run
    /// (ADR-0125).
    Failed {
        /// The sweep that failed.
        sweep: Box<Sweep>,
        /// How many of its source's polls in a row failed, or why that is
        /// not known.
        polls: Result<u32, String>,
        /// How many may fail in a row before one fails the run.
        most: u32,
    },
    /// The source's registry has no such package yet, and the source waits
    /// for its first version until a time, after which a poll that still
    /// finds none fails (ADR-0122).
    Unpublished {
        /// When the wait ends.
        until: Timestamp,
        /// What became of the source's cursor, which keeps when the wait
        /// began.
        cursor: Remembered,
    },
}

impl Sweep {
    /// Whether it is a failure of its source's poll: the source not read
    /// for any reason but the run's limit (ADR-0133), or what it read not
    /// remembered (ADR-0125).
    #[must_use]
    pub const fn failed(&self) -> bool {
        match self {
            Self::Stopped(Stop::Limit(_)) => false,
            Self::Stopped(_) | Self::Failed { .. } => true,
            Self::Polled { cursor, .. }
            | Self::Reported { cursor, .. }
            | Self::Unpublished { cursor, .. } => matches!(cursor, Remembered::Failed(_)),
            _ => false,
        }
    }

    /// Whether a failed sweep fails the run: its source's forge refused
    /// the read as it refuses every later one, as many of its source's
    /// polls in a row failed as `[run] failing_polls` lets, or how many is
    /// not known (ADR-0125).
    #[must_use]
    pub fn fails_the_run(&self) -> bool {
        match self {
            Self::Failed { sweep, polls, most } => {
                sweep.refused().is_some() || !polls.as_ref().is_ok_and(|polls| polls < most)
            }
            failed => failed.failed(),
        }
    }

    /// The status its source's forge refused the read with, where it
    /// refuses every later read the same until its config or token changes
    /// (ADR-0125).
    #[must_use]
    pub const fn refused(&self) -> Option<u16> {
        match self {
            Self::Stopped(Stop::Denied(status, _)) => Some(*status),
            _ => None,
        }
    }
}

/// An event a poll announced, and what every route did with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fresh {
    /// The event.
    pub event: Event,
    /// What every route that takes it did with it.
    pub announced: Vec<Announced>,
    /// When it is announced, where it is a tag held back for its Release
    /// (ADR-0032).
    pub held: Option<Timestamp>,
}

/// What became of a source's cursor after a poll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remembered {
    /// It remembers every event found.
    Advanced,
    /// It stays as it was, as a route stopped, so the next poll offers the
    /// same events again.
    Kept,
    /// It could not be written, for this reason, so the next poll offers the
    /// same events again.
    Failed(Stop),
    /// It stays as it was, as the run's time or requests ran out before
    /// every event found was taken, for this reason, so the next poll
    /// offers the rest again (ADR-0133).
    Limited(Stop),
}

pub(crate) fn stored(error: impl std::fmt::Display) -> Stop {
    Stop::Store(error.to_string())
}

/// What one poll found and announced, the signals it asked for the first
/// time since its cursor, and the cursor to remember where every route has
/// its events, or why it stays as it was.
pub(crate) struct Found {
    pub(crate) count: usize,
    pub(crate) begun: BTreeSet<Signal>,
    pub(crate) cut: bool,
    pub(crate) announced: Vec<Fresh>,
    pub(crate) advanced: Result<Cursor, Remembered>,
    pub(crate) withdrawn: Vec<Sweep>,
    pub(crate) unpublished: Option<Timestamp>,
}

/// Where a poll that found nothing to read stops.
pub(crate) fn halted(unpolled: Unpolled) -> Stop {
    match unpolled {
        Unpolled::Unreachable(reason) => Stop::Unreachable(reason),
        Unpolled::RateLimited(reason) => Stop::RateLimited(reason),
        unpolled => match unpolled.refused() {
            Some(status) => Stop::Denied(status, unpolled.into_reason()),
            None => Stop::Source(unpolled.into_reason()),
        },
    }
}

/// The events of `found` to announce: with no cursor every one from
/// `since` on where it is given, and otherwise as [`fresh_since`] says,
/// the signals of `begun` asked for the first time, none whose fixed time
/// is before `oldest`, past which the ledger may have forgotten it
/// (ADR-0128).
fn unseen(
    cursor: Option<&Cursor>,
    found: &[Event],
    (since, oldest): (Option<Timestamp>, Option<Timestamp>),
    (backfill, begun): (usize, &BTreeSet<Signal>),
) -> Vec<Event> {
    match (cursor, since) {
        (None, Some(since)) => found
            .iter()
            .filter(|event| event.occurred() >= since)
            .cloned()
            .collect(),
        _ => fresh_since(cursor, found.to_vec(), (backfill, begun), oldest),
    }
}

/// The oldest time an event of a fixed time a poll at `now` announces
/// has: as old as the ledger keeps what it announced, where it forgets
/// it at all (ADR-0128).
fn oldest(config: &Config, now: Timestamp) -> Option<Timestamp> {
    config
        .retention
        .ledger
        .map(|kept| now.checked_sub(kept).unwrap_or(Timestamp::MIN))
}

/// What `polled`, `poll`'s answer since `cursor`, holds that it has not
/// seen, each event announced as `source`'s under `holder`, or nothing
/// where it says nothing changed. Where `since` is given and there is no
/// cursor, every event from then on is fresh; otherwise only the newest
/// `backfill`.
async fn found<S: Store, C: Clock, G: Signer + Random, H: Http>(
    (config, connected, ports): (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    (source, within): (&SourceName, Within<'_>),
    (poll, polled): (&dyn Poll, Option<Polled>),
    (cursor, since, backfill): (Option<&Cursor>, Option<Timestamp>, usize),
    holder: &str,
) -> Result<Option<Found>, Stop> {
    let holding = poll.tag_window().map(|window| Holding {
        window,
        member: None,
    });
    let unpublished = polled
        .as_ref()
        .and_then(|polled| polled.unpublished)
        .zip(poll.unpublished_window())
        .map(|(since, window)| since.checked_add(window).unwrap_or(Timestamp::MAX));
    let found = announced_found(
        (config, connected, ports),
        (source, within, holding),
        (polled, poll.remembered()),
        (cursor, since, backfill),
        holder,
    )
    .await?;
    Ok(found.map(|found| Found {
        unpublished,
        ..found
    }))
}

/// What `polled`, a poll's answer since `cursor`, holds that it has not
/// seen, `cursor` read first under each identity `polled` renames, each
/// event announced as `source`'s under `holder` within `within`,
/// with the cursor to remember, holding `remembered` identities, where
/// every route has its events; nothing where it says nothing changed. What
/// each project last announced is kept once for every event, before the
/// cursor; where the run's time or requests run out, no further event is
/// taken and the cursor stays, so the next poll offers the rest (ADR-0133).
pub(crate) async fn announced_found<S: Store, C: Clock, G: Signer + Random, H: Http>(
    (config, connected, ports): (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    (source, within, holding): (&SourceName, Within<'_>, Option<Holding<'_>>),
    (polled, remembered): (Option<Polled>, usize),
    (cursor, since, backfill): (Option<&Cursor>, Option<Timestamp>, usize),
    holder: &str,
) -> Result<Option<Found>, Stop> {
    let Some(releases) = polled else {
        return Ok(None);
    };
    let renamed = cursor
        .filter(|_| !releases.renamed.is_empty())
        .map(|cursor| cursor.renaming(&releases.renamed));
    let cursor = renamed.as_ref().or(cursor);
    let fresh_events = unseen(
        cursor,
        &releases.events,
        (since, oldest(config, ports.clock.now())),
        (backfill, &releases.begun),
    );
    let mut announced = Vec::new();
    let mut later = Later::new();
    let mut settled = true;
    let mut limited = None;
    for event in fresh_events.into_iter().rev() {
        if let Err(stop) = taking(config, ports).await {
            limited = Some(stop);
            break;
        }
        if let Some(holding) = holding
            && let Some(due) = held(ports, (source, holding), &event).await?
        {
            announced.push(Fresh {
                event,
                announced: Vec::new(),
                held: Some(due),
            });
            continue;
        }
        let outcomes = announced_within(
            (config, connected, ports),
            (source, &event, within),
            holder,
            Some(&mut later),
        )
        .await;
        settled &= !outcomes
            .iter()
            .any(|outcome| matches!(outcome.outcome, Outcome::Stopped { .. }));
        let limit = outcomes.iter().find_map(|outcome| match &outcome.outcome {
            Outcome::Stopped {
                reason: reason @ Stop::Limit(_),
                ..
            } => Some(reason.clone()),
            _ => None,
        });
        announced.push(Fresh {
            event,
            announced: outcomes,
            held: None,
        });
        if limit.is_some() {
            crate::recorded::entries_kept(config, ports).await;
            limited = limit;
            break;
        }
    }
    let kept = later_kept(ports.store, &later, config.announce.latest_attempts).await;
    let advanced = match (kept, limited) {
        (Err(stop), _) => Err(Remembered::Failed(stop)),
        (Ok(()), Some(stop)) => Err(Remembered::Limited(stop)),
        (Ok(()), None) if settled => Ok(cursor
            .cloned()
            .unwrap_or_default()
            .advanced(&releases, remembered)),
        (Ok(()), None) => Err(Remembered::Kept),
    };
    Ok(Some(Found {
        count: releases.events.len(),
        begun: cursor.map_or_else(BTreeSet::new, |_| releases.begun.clone()),
        cut: releases.cut,
        announced,
        advanced,
        withdrawn: Vec::new(),
        unpublished: None,
    }))
}

/// Whether the run's budget lets a poll take one more source or event, and
/// else the stop, the run's activity entries kept first so a run stopped
/// there keeps what it did (ADR-0133).
pub(crate) async fn taking<S: Store, C: Clock, G>(
    config: &Config,
    ports: &Ports<'_, S, C, G>,
) -> Result<(), Stop> {
    let taken = ports.budget.allows(ports.clock.now(), 1);
    if taken.is_err() {
        crate::recorded::entries_kept(config, ports).await;
    }
    taken
}

/// What became of a write of a cursor.
pub(crate) fn remembered(written: Result<Written, StoreError>, what: &str) -> Remembered {
    match written {
        Ok(Written::Written(_)) => Remembered::Advanced,
        Ok(Written::Conflict) => {
            Remembered::Failed(Stop::Store(format!("another run moved {what} first")))
        }
        Err(error) => Remembered::Failed(stored(error)),
    }
}

/// What a source polled as one is read through: its own poll, or another
/// herald's feed with what checks its signatures.
#[derive(Clone, Copy)]
enum Reader<'a> {
    Poll(&'a dyn Poll),
    Pull(&'a dyn Pull, &'a dyn DynVerifier),
}

async fn sweep<S: Store, C: Clock, G: Signer + Random, H: Http>(
    flow: (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    (source, record): (
        &PreparedSource,
        Result<Option<Versioned<Cursor>>, StoreError>,
    ),
    reader: Reader<'_>,
    http: &H,
    run: &str,
) -> Result<Vec<Sweep>, Stop> {
    let ports = flow.2;
    taking(flow.0, ports).await?;
    let record = record.map_err(stored)?;
    let cursor = record.as_ref().map(|record| &record.value);
    let holder = format!("{run}/{}", source.name.as_str());
    let read = match reader {
        Reader::Poll(poll) => {
            let polled = match poll.polled(http, cursor, ports.clock.now()).await {
                Err(Unpolled::Missing(reason)) => return Ok(vec![Sweep::Missing(reason)]),
                polled => polled.map_err(halted)?,
            };
            found(
                flow,
                (&source.name, Within::default()),
                (poll, polled),
                (cursor, None, source.backfill),
                &holder,
            )
            .await?
        }
        Reader::Pull(pull, verifier) => {
            pulled::found(
                flow,
                (&source.name, Within::default()),
                (pull, verifier, http),
                (cursor, source.backfill),
                &holder,
            )
            .await?
        }
    };
    let Some(found) = read else {
        return Ok(vec![Sweep::Unchanged]);
    };
    let cursor = match &found.advanced {
        Ok(advanced) => {
            let expected = record.as_ref().map(|record| record.version);
            let written = ports
                .store
                .cursors()
                .put_cursor(&source.name, advanced, expected)
                .await;
            remembered(written, "the source's cursor")
        }
        Err(unadvanced) => unadvanced.clone(),
    };
    let remembers = match (&cursor, &found.advanced) {
        (Remembered::Advanced, Ok(advanced)) => advanced.seen.len(),
        _ => record.as_ref().map_or(0, |record| record.value.seen.len()),
    };
    let polled = match found.unpublished {
        Some(until) => Sweep::Unpublished { until, cursor },
        None => Sweep::Polled {
            first: record.is_none(),
            begun: found.begun,
            cut: found.cut,
            found: found.count,
            announced: found.announced,
            cursor,
            remembers,
        },
    };
    Ok(once(polled).chain(found.withdrawn).collect())
}

/// The round of `source`, polled as one through `reader`, with its cursor
/// as read, the project it last claimed noted in `claims`.
async fn one<'a, S: Store, C: Clock, G: Signer>(
    ports: &Ports<'_, S, C, G>,
    claims: &mut Claims,
    source: &PreparedSource,
    reader: Reader<'a>,
) -> Round<'a> {
    let read = ports.store.cursors().cursor(&source.name).await;
    match &read {
        Ok(record) => {
            if let Some(project) = record
                .as_ref()
                .and_then(|record| record.value.project.as_deref())
            {
                claims.source(&source.name, project);
            }
        }
        Err(_) => claims.unread(&source.name),
    }
    Round::One(reader, Box::new(read))
}

/// One source's round, once every owner is reconciled: a source polled
/// as one, with its cursor as read, or an owner's members.
enum Round<'a> {
    One(
        Reader<'a>,
        Box<Result<Option<Versioned<Cursor>>, StoreError>>,
    ),
    Many(&'a dyn Expand, Result<Box<members::Owning>, Vec<Swept>>),
}

/// Every source of `connected` polled, and each event it has not seen
/// announced to every route that takes it (ADR-0003). A source's cursor
/// remembers what it found only once every route has its events, so a
/// route that stopped is offered them again by the next poll. As many
/// sources as `[run] sources` says are polled at once, one at a time where
/// the store writes one record at a time (ADR-0025). Each source takes its
/// leases under `run` and its own name, so two sources finding one event
/// never both send it.
/// A source pulling another herald's feed checks its answers through
/// `verifier` (ADR-0049). Then each report whose window began is announced
/// once (ADR-0055).
pub async fn poll<S: Store, C: Clock, G: Signer + Sealer + Random, H: Http>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    verifier: &dyn DynVerifier,
    run: &str,
) -> Vec<Swept> {
    poll_heard((config, connected, ports), verifier, run, &|_: &Swept| {}).await
}

/// [`poll`], each sweep heard by `heard` as soon as it is done, so a run
/// stopped part-way has told what it did (ADR-0133).
pub async fn poll_heard<S: Store, C: Clock, G: Signer + Sealer + Random, H: Http, F: Fn(&Swept)>(
    (config, connected, ports): (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    verifier: &dyn DynVerifier,
    run: &str,
    heard: &F,
) -> Vec<Swept> {
    let mut swept = polled(config, connected, ports, verifier, (run, None), heard).await;
    let reported = crate::report::reported((config, connected, ports), run).await;
    reported.iter().for_each(heard);
    swept.extend(reported);
    swept
}

/// What the source `source` did, as `outcome` says.
fn swept(source: &SourceName, outcome: Sweep) -> Swept {
    Swept {
        source: source.clone(),
        member: None,
        outcome,
    }
}

/// Each installation the sources read given a token for the round: why the
/// sources reading one that could not be minted are not polled, and the
/// sweeps of those `polling` sweeps, with a note for each source whose
/// token the store did not keep.
pub(crate) async fn minting<S: Store, C: Clock, G: Signer + Sealer, H: Http>(
    (config, connected, ports): (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    polling: impl Fn(&SourceName) -> bool,
) -> (BTreeMap<SourceName, Stop>, Vec<Swept>) {
    let (unminted, unkept) =
        installations::refreshed(&connected.mintings, ports, config.store.kind()).await;
    let stopped = unminted
        .iter()
        .map(|(source, stop)| (source, Sweep::Stopped(stop.clone())));
    let noted = unkept.iter().flat_map(|unkept| {
        unkept
            .sources
            .iter()
            .map(|source| (source, Sweep::Unkept(unkept.why.clone())))
    });
    let swept = stopped
        .chain(noted)
        .filter(|(source, _)| polling(source))
        .map(|(source, outcome)| swept(source, outcome))
        .collect();
    (unminted, swept)
}

/// Every held record due now released, as a host that sleeps to the
/// earliest due does when it wakes (ADR-0096 decision 8).
pub async fn release_due<S: Store, C: Clock, G: Signer + Random, H: Http>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    run: &str,
) -> Vec<Swept> {
    released_held((config, connected, ports), run).await
}

/// When the next record the store holds back falls due after now: a tag
/// waiting for its Release, a group not yet announced, or what a route
/// holds for its quiet hours; none where it holds none, or keeps none.
pub async fn next_due<S: Store, C: Clock, G>(ports: &Ports<'_, S, C, G>) -> Option<Timestamp> {
    let now = ports.clock.now();
    ports
        .store
        .waiting()?
        .every_pending()
        .await
        .ok()?
        .into_iter()
        .filter(|kept| !kept.value.landed)
        .map(|kept| kept.value.due)
        .filter(|due| *due > now)
        .min()
}

/// Every held event whose window passed, released; where the held events
/// cannot be read, each source that holds them stopped.
async fn released_held<S: Store, C: Clock, G: Signer + Random, H: Http>(
    (config, connected, ports): (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    run: &str,
) -> Vec<Swept> {
    match held::announce_held(config, connected, ports, run).await {
        Ok(released) => released,
        Err(stop) => config
            .sources
            .iter()
            .filter(|(_, options)| options.holds())
            .map(|(source, _)| swept(source, Sweep::Stopped(stop.clone())))
            .collect(),
    }
}

/// [`poll`], sweeping the source `only` alone where it names one, as a
/// webhook of a tag asks (ADR-0032); every owner is still listed, so each
/// member's project is checked against every other's.
pub(crate) async fn polled<
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    H: Http,
    F: Fn(&Swept),
>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    verifier: &dyn DynVerifier,
    (run, only): (&str, Option<&SourceName>),
    heard: &F,
) -> Vec<Swept> {
    let flow = (config, connected, ports);
    let polling = |name: &SourceName| only.is_none_or(|only| only == name);
    let mut released = released_held(flow, run).await;
    let (unminted, noted) = minting(flow, polling).await;
    released.extend(noted);
    released.iter().for_each(heard);
    let minted = |source: &PreparedSource| !unminted.contains_key(&source.name);
    let at_once = at_once(ports.store, config.run.sources).get();
    let owners: Vec<(&SourceName, Result<members::Owning, Vec<Swept>>)> = stream::iter(
        connected
            .sources
            .iter()
            .filter(|(source, _)| minted(source))
            .filter_map(|(source, http)| match &source.poll {
                Polling::Many(expand) => Some((source, expand, http)),
                Polling::One(_) | Polling::Pull(_) | Polling::Unpolled => None,
            })
            .map(|(source, expand, http)| async move {
                (
                    &source.name,
                    members::reconciled(flow, (source, expand.as_ref(), http)).await,
                )
            }),
    )
    .buffered(at_once)
    .collect()
    .await;
    let mut owners: BTreeMap<&SourceName, Result<members::Owning, Vec<Swept>>> =
        owners.into_iter().collect();
    let mut claims = Claims::of(config);
    let mut rounds = Vec::new();
    for (source, http) in &connected.sources {
        if !minted(source) {
            claims.unread(&source.name);
            continue;
        }
        let round = match &source.poll {
            Polling::One(poll) => {
                one(ports, &mut claims, source, Reader::Poll(poll.as_ref())).await
            }
            Polling::Pull(pull) => {
                one(
                    ports,
                    &mut claims,
                    source,
                    Reader::Pull(pull.as_ref(), verifier),
                )
                .await
            }
            Polling::Unpolled => continue,
            Polling::Many(expand) => {
                let owning = owners.remove(&source.name).unwrap_or(Err(Vec::new()));
                match &owning {
                    Ok(owning) => claims.members((&source.name, expand.as_ref()), owning.taken()),
                    Err(_) => claims.unread(&source.name),
                }
                Round::Many(expand.as_ref(), owning.map(Box::new))
            }
        };
        if polling(&source.name) {
            rounds.push((source, http, round));
        }
    }
    let claims = &claims;
    let swept: Vec<Vec<Swept>> =
        stream::iter(rounds.into_iter().map(|(source, http, round)| async move {
            match round {
                Round::One(reader, cursor) => {
                    let one: Vec<Swept> = sweep(flow, (source, *cursor), reader, http, run)
                        .await
                        .unwrap_or_else(|stop| vec![Sweep::Stopped(stop)])
                        .into_iter()
                        .map(|outcome| swept(&source.name, outcome))
                        .collect();
                    one.iter().for_each(heard);
                    one
                }
                Round::Many(expand, Ok(owning)) => {
                    members::finished(
                        flow,
                        (source, expand, http),
                        (*owning, claims),
                        (run, heard),
                    )
                    .await
                }
                Round::Many(_, Err(stopped)) => {
                    stopped.iter().for_each(heard);
                    stopped
                }
            }
        }))
        .buffered(at_once)
        .collect()
        .await;
    released.extend(swept.into_iter().flatten());
    released
}

mod claims;
pub(crate) mod held;
mod members;
pub(crate) mod pulled;

use claims::Claims;
use held::{Holding, held};
use lunarlight_rand::Random;

pub use held::{announce_held, held_or_announced};

pub(crate) use members::bounded;
