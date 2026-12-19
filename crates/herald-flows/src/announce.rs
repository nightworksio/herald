//! An event announced to every route that takes it, each step once,
//! finishing what an earlier run left (ADR-0005).

use std::convert::Infallible;
use std::num::NonZeroUsize;

use herald_config::{Config, People};
use herald_core::{
    Announcement, Entry, Event, Facts, Identity, Key, KindSpecs, Marker, Marks, MentionStyle,
    Pinning, Plan, Planned, Profile, Reach, Revise, Revision, RouteId, Sent, Showing, SourceName,
    State, Step, Subject, Templates, Threads, Visibility, plan, regrouped, revise, revised,
    schedules, steps,
};
use herald_kinds::Signing;
use herald_ports::{
    Fenced, Ledger, Markers, MarkersError, Notes, Pins, Schedules, Store, Subscriptions, Version,
    Written, marker,
};
use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::{Clock, DynTimer};
use lunarlight_crypto::Signer;
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_socket::DynDialer;

mod deliveries;
mod feeding;

use crate::budget::Budget;
use crate::recorded::Recorded;

mod heard;
mod latest;
mod offers;
mod pushing;
mod reaching;
mod replacing;
mod routed;
mod sealing;
mod withdrawing;
mod within;
mod zoning;

use crate::prepare::{Connected, PreparedRoute};
pub(crate) use feeding::PRIVATE;
use heard::Heard;
pub(crate) use latest::{kept_latest, later_kept};
pub(crate) use pushing::{ASKED, UNSHARED};
pub use reaching::{app_routes, unmentioned, unrouted_reason};
pub(crate) use sealing::sealed;
pub(crate) use withdrawing::{Asked, undeletable};
pub use within::announce_within;
pub(crate) use within::{Later, announced_within};

/// The ports an announcement goes through, beside each route's `Http`.
pub struct Ports<'a, S, C, G> {
    /// Where the ledger and the rest are kept.
    pub store: &'a S,
    /// The time.
    pub clock: &'a C,
    /// What computes each post's markers.
    pub signer: &'a G,
    /// What opens the connections a destination names (ADR-0094).
    pub streams: &'a dyn DynDialer,
    /// What bounds each wait on those connections, where the host has one.
    pub timer: Option<&'a dyn DynTimer>,
    /// What the run may still spend before its host stops it.
    pub budget: Budget<'a>,
    /// The run its activity entries are kept as, where it keeps any.
    pub recorded: Option<Recorded<'a>>,
}

/// What one route did with an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announced {
    /// The route.
    pub route: RouteId,
    /// What it did.
    pub outcome: Outcome,
}

/// What a route did with an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Every step it asked for has landed, these by this run.
    Sent {
        /// The steps this run landed.
        steps: Vec<Step>,
    },
    /// An earlier run announced it; nothing was sent.
    AlreadyAnnounced,
    /// It edits an announcement the route never made; nothing was sent.
    Unedited,
    /// It announces each project as an actor of its own, and the event's
    /// project names none, for this reason; nothing was sent.
    Skipped(String),
    /// It joined the group of its key, announced as one when due; nothing
    /// was sent.
    Gathered {
        /// The key of its group.
        key: String,
        /// When the group is due.
        due: Timestamp,
    },
    /// The route holds it for its quiet hours, announced when they end;
    /// nothing was sent (ADR-0096).
    Quieted {
        /// When they end.
        until: Timestamp,
        /// Their end as a wall-clock time and zone, such as "08:00
        /// Europe/Amsterdam".
        told: String,
    },
    /// Another run holds it; nothing was sent by this one.
    Held {
        /// The run holding it.
        by: String,
        /// When its hold lapses.
        until: Timestamp,
    },
    /// It went to a route a view's advisories section was sent to: sent,
    /// or stopped where `stopped` says, how many steps it took, whether the
    /// post changed and why it stopped untold, so nothing a run says tells
    /// the section's size, when it changed or what the destination answered
    /// (ADR-0067).
    Sealed {
        /// Whether it stopped; the next run sends what remains.
        stopped: bool,
    },
    /// The run stopped part-way; the next run sends what remains.
    Stopped {
        /// The steps this run landed.
        landed: Vec<Step>,
        /// The steps still to send.
        remaining: Vec<Step>,
        /// Why it stopped.
        reason: Stop,
    },
}

/// Why a route stopped part-way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// The destination asked to be asked again after this long.
    RetryAfter(SignedDuration),
    /// The destination refused a step, for this reason.
    Refused(String),
    /// The destination could not be reached.
    Unreachable(String),
    /// The destination's own posts could not be read back to learn whether
    /// a step an earlier run attempted landed, so it is not sent again.
    Unread(String),
    /// The store could not be read or written, or another run wrote first.
    Store(String),
    /// A template could not render the event.
    Template(String),
    /// A marker could not be computed.
    Marker(String),
    /// An offer a post's button names could not be drawn or kept
    /// (ADR-0098).
    Offer(String),
    /// An event's envelope could not be proved by the instance's key.
    Proof(String),
    /// A polled source could not be read.
    Source(String),
    /// A polled source's forge refused its read with the status, as the
    /// reason says, and refuses every later one the same until its config
    /// or token changes (ADR-0125).
    Denied(u16, String),
    /// A polled source's forge answered that its rate limit was reached.
    RateLimited(String),
    /// The host's limit on the run's time or outbound requests was near,
    /// so no further send was started.
    Limit(String),
}

pub(crate) struct Run<'a, S, C, G, H> {
    pub(crate) ports: &'a Ports<'a, S, C, G>,
    pub(crate) route: &'a PreparedRoute,
    pub(crate) kinds: &'a KindSpecs,
    /// The people a route mentioning one by an attribute names (ADR-0115).
    pub(crate) people: &'a People,
    pub(crate) http: &'a H,
    pub(crate) holder: &'a str,
    pub(crate) lease: SignedDuration,
    /// How long the ledger keeps an entry no run claimed since, for ever
    /// where `None`.
    pub(crate) kept: Option<SignedDuration>,
    /// Who may see the event, as the routing worked it out: its own
    /// visibility, its origin's, private for an owner's member saying
    /// nothing of it, and public otherwise.
    pub(crate) seen: Visibility,
    /// The view the event reports, where it is a report.
    pub(crate) view: Option<Showing<'a>>,
    /// Whether the route is or was sent a view's advisories section: its
    /// living post is then deleted and posted anew where its destination
    /// keeps what an edit replaced (ADR-0067).
    pub(crate) advised: bool,
    /// The source reading a rule's event's repository, and its kind, where
    /// the event is a rule's (ADR-0098).
    pub(crate) ruled: Option<&'a (SourceName, &'static str)>,
    /// Whether the event's pull request's repository has a merge queue
    /// taking a chat gesture, so its post may offer Queue and Dequeue
    /// (ADR-0098).
    pub(crate) chatted: bool,
}

impl<S, C, G, H> Clone for Run<'_, S, C, G, H> {
    fn clone(&self) -> Self {
        Self {
            ports: self.ports,
            route: self.route,
            kinds: self.kinds,
            people: self.people,
            http: self.http,
            holder: self.holder,
            lease: self.lease,
            kept: self.kept,
            seen: self.seen,
            view: self.view,
            advised: self.advised,
            ruled: self.ruled,
            chatted: self.chatted,
        }
    }
}

/// The steps a run took that did not land, and why the first of them did
/// not.
type Unlanded = (Vec<Step>, Stop);

/// Where a route's announcement stands as it is sent.
struct Progress {
    entry: Entry,
    version: Version,
    landed: Vec<Step>,
}

async fn mac<G: Signer>(signer: &G, key: &Secret<String>, message: &[u8]) -> Result<Marker, Stop> {
    marker(signer, key, message)
        .await
        .map_err(|error| Stop::Marker(error.to_string()))
}

pub(crate) fn stored(error: impl std::fmt::Display) -> Stop {
    Stop::Store(error.to_string())
}

impl<'a, S: Store, C: Clock, G: Signer + Random, H: Http> Run<'a, S, C, G, H> {
    async fn marks(&self, key: &Key) -> Result<Marks, Stop> {
        let secret = &self.route.marker_key;
        let route = &self.route.config.route.id;
        Ok(Marks {
            route: mac(self.ports.signer, secret, &Marker::route_message(route)).await?,
            announcement: mac(self.ports.signer, secret, &Marker::message(key)).await?,
        })
    }

    async fn write(&self, progress: &mut Progress) -> Result<(), Stop> {
        let until = self
            .ports
            .clock
            .now()
            .checked_add(self.lease)
            .unwrap_or(Timestamp::MAX);
        progress.entry = progress.entry.clone().renewed(self.holder, until);
        let written = self
            .ports
            .store
            .ledger()
            .put_entry(&progress.entry, Some(progress.version))
            .await
            .map_err(stored)?;
        match written {
            Written::Written(version) => {
                progress.version = version;
                Ok(())
            }
            Written::Conflict => Err(Stop::Store(
                "another run wrote the announcement's ledger entry first".to_owned(),
            )),
        }
    }

    async fn landed(&self, step: &Step, facts: Facts, progress: &mut Progress) -> Result<(), Stop> {
        progress.entry = progress.entry.clone().landed(step.clone(), facts.clone());
        self.write(progress).await?;
        progress.landed.push(step.clone());
        let route = &self.route.config.route;
        let threads = self.route.reached.profile().features.threads;
        let opened = match step {
            Step::OpenThread | Step::Post if threads != Threads::None => facts.thread,
            _ => None,
        };
        if let (Some(thread), Some(wanted)) = (opened, &route.delivery.thread) {
            let due = schedules(
                progress.entry.key,
                &route.id,
                wanted,
                &thread,
                self.ports.clock.now(),
            );
            self.ports
                .store
                .schedules()
                .put_schedules(&due, &[])
                .await
                .map_err(stored)?;
        }
        if *step == Step::Unpin
            && route.delivery.pin == Some(Pinning::Store)
            && let Some(post) = progress
                .entry
                .facts(&Step::Post)
                .and_then(|facts| facts.message.clone())
        {
            self.ports
                .store
                .pins()
                .put_pinned(&route.id, &post)
                .await
                .map_err(stored)?;
        }
        Ok(())
    }

    async fn take(
        &self,
        step: &Step,
        verify_first: bool,
        announcement: &mut Announcement,
        progress: &mut Progress,
    ) -> Result<(), Stop> {
        let route = &self.route.config.route;
        if verify_first && let Some(facts) = self.read_back(step, announcement, progress).await? {
            return self.landed(step, facts, progress).await;
        }
        if *step == Step::Unpin && route.delivery.pin == Some(Pinning::Store) {
            announcement.replaces = self
                .ports
                .store
                .pins()
                .pinned(&route.id)
                .await
                .map_err(stored)?;
            if announcement.replaces.is_none() {
                return self.landed(step, Facts::default(), progress).await;
            }
        }
        let first = progress.entry.sent_at(step).is_none();
        progress.entry = progress
            .entry
            .clone()
            .attempted(step.clone(), self.ports.clock.now());
        self.write(progress).await?;
        let heard = Heard::new(self.http);
        let streams = Fenced::new(self.ports.streams, self.route.reached.streams_to());
        let sent = self
            .route
            .reached
            .send(
                &heard,
                Signing {
                    signer: self.ports.signer,
                    now: self.ports.clock.now(),
                    streams: &streams,
                    clock: self.ports.clock,
                    timer: self.ports.timer,
                },
                step,
                announcement,
                &route.delivery,
                &progress.entry,
            )
            .await
            .map_err(|error| Stop::Unreachable(error.to_string()))?;
        match sent {
            Sent::Landed(facts) => {
                self.noted(step, announcement, progress).await?;
                let message = facts.message.clone();
                self.landed(step, facts, progress).await?;
                self.offered(step, announcement, message.as_deref()).await
            }
            Sent::RetryAfter(after) => Err(Stop::RetryAfter(after)),
            Sent::Refused(reason) => {
                if first && heard.declined(|answer| self.route.reached.declines(answer)) {
                    progress.entry = progress.entry.clone().refused(step);
                }
                Err(Stop::Refused(reason))
            }
        }
    }

    /// The facts of `step` an earlier run landed, read back from the route's
    /// own posts, where they show it landed.
    async fn read_back(
        &self,
        step: &Step,
        announcement: &Announcement,
        progress: &Progress,
    ) -> Result<Option<Facts>, Stop> {
        let found = self
            .found(&progress.entry.key, &announcement.marks.announcement)
            .await?;
        Ok(found.as_ref().and_then(|found| found.facts(step)).cloned())
    }

    /// What the route's own posts marked `marker` show of the announcement
    /// `key`, where its destination reads them back.
    async fn found(&self, key: &Key, marker: &Marker) -> Result<Option<Entry>, Stop> {
        if !self.route.reached.profile().features.reads_back {
            return Ok(None);
        }
        self.route
            .reached
            .read(self.http)
            .entry(key, marker)
            .await
            .map_err(|error| match error {
                MarkersError::RetryAfter { after } => Stop::RetryAfter(after),
                MarkersError::Unreadable { .. } => Stop::Unread(error.to_string()),
            })
    }

    /// Keeps the Note the route's actor published with `step`, where it is
    /// the post or its edit and the route serves what it publishes.
    async fn noted(
        &self,
        step: &Step,
        announcement: &Announcement,
        progress: &Progress,
    ) -> Result<(), Stop> {
        if matches!(step, Step::Post | Step::Edit { part: 0, .. })
            && let Some((actor, published)) = self.route.reached.published(announcement)
        {
            self.ports
                .store
                .notes()
                .put_note(
                    actor,
                    &progress.entry.key,
                    &published,
                    self.ports.clock.now(),
                )
                .await
                .map_err(stored)?;
        }
        Ok(())
    }

    async fn rendered(
        &self,
        subject: Subject<'_>,
        templates: &Templates,
        profile: &Profile,
        marks: Marks,
    ) -> Result<Announcement, Stop> {
        let route = &self.route.config.route;
        let event = subject.event;
        let mut announcement = herald_core::announce(
            subject,
            route,
            templates,
            (profile, &|candidate| self.route.reached.fits(candidate)),
            herald_core::itself::VERSION,
            marks,
            self.kinds.links(event.kind()),
        )
        .map_err(|error| Stop::Template(error.to_string()))?;
        let mut mentioned: Vec<String> = Vec::new();
        if let Some(attribute) = &route.delivery.mentions.people {
            let (name, id) = self
                .people
                .mentioned(&route.destination, (event, attribute))
                .map_err(|why| Stop::Template(why.to_string()))?;
            announcement.named = Some(name.to_owned());
            mentioned.push(id.to_owned());
        }
        if route.delivery.mentions.subscribers
            && let MentionStyle::Users(_) = profile.features.mentions
        {
            for project in projects(subject) {
                let kept = self
                    .ports
                    .store
                    .subscriptions()
                    .subscribers(&route.destination, project)
                    .await
                    .map_err(stored)?;
                for subscription in kept {
                    if !mentioned.contains(&subscription.subscriber) {
                        mentioned.push(subscription.subscriber);
                    }
                }
            }
        }
        if let MentionStyle::Users(room) = profile.features.mentions {
            let mut messages = room.spread(mentioned).into_iter();
            announcement.mentioned = messages.next().unwrap_or_default();
            announcement.mentioned_after = messages.collect();
        } else {
            announcement.mentioned = mentioned;
        }
        announcement.acts = self.acts(event)?;
        Ok(announcement)
    }

    pub(crate) async fn announce(&self, event: &Event, templates: &Templates) -> Outcome {
        if let Some(fed) = self.route.reached.feeds() {
            return self.fed(fed, event).await;
        }
        if let Some(pushed) = self.route.reached.pushes() {
            return self.pushed(pushed, event).await;
        }
        let route = &self.route.config.route.id;
        let key = Key::derive(route, event.identity());
        if let Ok(outcome) = self
            .announced(key, self.subject(event), templates, Some(Reposted))
            .await
        {
            return outcome;
        }
        self.announce_anew(event, templates).await
    }

    /// What the route did with `event`, a Release posted anew under a key
    /// of its own apart from its tag's post.
    pub(crate) async fn announce_anew(&self, event: &Event, templates: &Templates) -> Outcome {
        let key = Key::derive(&self.route.config.route.id, &reposted(event.identity()));
        let Ok(outcome) = self
            .announced::<Infallible>(key, self.subject(event), templates, None)
            .await;
        outcome
    }

    /// `event` as the route announces it, with the view it reports.
    fn subject<'e>(&self, event: &'e Event) -> Subject<'e>
    where
        'a: 'e,
    {
        Subject {
            view: self.view,
            ..event.into()
        }
    }

    /// What the route did with `subject`, a group, announced under its key:
    /// posted, or its post edited to what the group now renders where the
    /// destination edits.
    pub(crate) async fn announce_group(
        &self,
        subject: Subject<'_>,
        templates: &Templates,
    ) -> Outcome {
        let key = Key::derive(&self.route.config.route.id, &subject.identity());
        let Ok(outcome) = self
            .announced::<Infallible>(key, subject, templates, None)
            .await;
        outcome
    }

    /// What the route did with `event` as the announcement `key`; or
    /// `repost`, where it gives one and the route posts a late Release
    /// anew under a key of its own.
    async fn announced<R>(
        &self,
        key: Key,
        subject: Subject<'_>,
        templates: &Templates,
        repost: Option<R>,
    ) -> Result<Outcome, R> {
        let (mut announcement, wanted, (revision, parts)) =
            match self.prepared(&key, subject, templates).await {
                Ok(prepared) => prepared,
                Err(reason) => return Ok(stopped(reason)),
            };
        let marker = announcement.marks.announcement.clone();
        let (planned, mut progress) = match self
            .claimed(key, &wanted, (&revision, parts, subject), (repost, &marker))
            .await
        {
            Ok(claimed) => claimed,
            Err(Claim::Reposted(repost)) => return Err(repost),
            Err(Claim::Done(outcome)) => return Ok(outcome),
        };
        let stop = self.taken(&planned, &mut announcement, &mut progress).await;
        Ok(self.released(stop, progress).await)
    }

    /// The announcement `key` of `event`, rendered for the route, the steps
    /// the route wants it sent in, and what it shows in how many parts.
    async fn prepared(
        &self,
        key: &Key,
        subject: Subject<'_>,
        templates: &Templates,
    ) -> Result<(Announcement, Vec<Step>, (Revision, u32)), Stop> {
        let marks = self.marks(key).await?;
        let profile = Profile {
            symbols: self.route.config.profile.symbols,
            ..self.route.reached.profile()
        };
        let announcement = self.rendered(subject, templates, &profile, marks).await?;
        let parts = u32::try_from(announcement.messages()).unwrap_or(u32::MAX);
        let follows = self.route.reached.follows().is_some();
        let delivery = &self.route.config.route.delivery;
        let wanted = steps(delivery, &profile.features, parts, follows);
        let link = announcement.link.as_deref();
        let revision = Revision::rendered(
            subject.event,
            std::iter::once(announcement.title.plain())
                .chain(announcement.parts.iter().map(herald_core::Text::body))
                .chain(link),
        );
        Ok((announcement, wanted, (revision, parts)))
    }

    /// What the route did with an event it announced before, found again:
    /// nothing, the entry of an event told by its identity alone, whose
    /// time is not fixed, marked found where the ledger would forget it
    /// within half its keep, so it is kept while its source still lists it,
    /// with at most one write each half keep (ADR-0005, ADR-0128).
    async fn found_again(
        &self,
        record: Option<herald_ports::Versioned<Entry>>,
        subject: Subject<'_>,
        now: Timestamp,
    ) -> Outcome {
        let (Some(record), Some(kept)) = (record, self.kept) else {
            return Outcome::AlreadyAnnounced;
        };
        let half = now.checked_sub(kept / 2).unwrap_or(Timestamp::MIN);
        if subject.event.fixed_time() || !record.value.expired(half) {
            return Outcome::AlreadyAnnounced;
        }
        let found = record.value.found_at(now);
        match self
            .ports
            .store
            .ledger()
            .put_entry(&found, Some(record.version))
            .await
        {
            Ok(_) => Outcome::AlreadyAnnounced,
            Err(error) => stopped(stored(error)),
        }
    }

    /// The steps the announcement `key` still needs, bringing a post that
    /// changed to `revision` where the route edits it, and its ledger entry
    /// claimed for this run; or else what the route did instead: an earlier
    /// run announced it, alone or in a group, another holds it, it could
    /// not be claimed, or it is posted anew as `repost`.
    async fn claimed<R>(
        &self,
        key: Key,
        wanted: &[Step],
        (revision, parts, subject): (&Revision, u32, Subject<'_>),
        (repost, marker): (Option<R>, &Marker),
    ) -> Result<(Vec<Planned>, Progress), Claim<R>> {
        let edited = subject.group.is_none() && subject.event.edited();
        let now = self.ports.clock.now();
        let record = self
            .ports
            .store
            .ledger()
            .entry(&key)
            .await
            .map_err(|error| Claim::Done(stopped(stored(error))))?;
        let entry = record.as_ref().map(|record| &record.value);
        if entry.is_some_and(|entry| entry.group.is_some()) {
            return Err(Claim::Done(Outcome::AlreadyAnnounced));
        }
        if edited && entry.is_none_or(|entry| entry.message(&Step::Post).is_none()) {
            return Err(Claim::Done(Outcome::Unedited));
        }
        let edits = self.route.reached.profile().features.edits;
        let delivery = &self.route.config.route.delivery;
        let replaces = self.advised && delivery.living && self.route.reached.keeps_edits();
        if replaces
            && entry.is_some_and(|entry| {
                entry.replacing.is_some()
                    || entry
                        .revision
                        .as_ref()
                        .is_some_and(|shown| shown.digest != revision.digest)
            })
            && let Some(record) = record.clone()
        {
            return self
                .replacing(record, (wanted, revision), (subject.event.source(), marker))
                .await;
        }
        let revising = entry.map(|entry| {
            let revised = if subject.group.is_some() || delivery.living {
                regrouped(entry, revision, edits)
            } else {
                revise(entry, revision, delivery, edits)
            };
            (entry, revised)
        });
        let (wanted, shown) = match (revising, repost) {
            (Some((_, Revise::Post)), Some(repost)) => return Err(Claim::Reposted(repost)),
            (Some((entry, Revise::Edit)), _) => (revised(entry, revision, parts), revision),
            (Some((entry, _)), _) => match &entry.revision {
                Some(shown) if shown.digest != revision.digest => (wanted.to_vec(), shown),
                _ => (resumed(entry).unwrap_or_else(|| wanted.to_vec()), revision),
            },
            (None, _) => (wanted.to_vec(), revision),
        };
        let planned = match plan(entry, &wanted, self.holder, now) {
            Plan::Complete => {
                return Err(Claim::Done(self.found_again(record, subject, now).await));
            }
            Plan::Held { by, until } => return Err(Claim::Done(Outcome::Held { by, until })),
            Plan::Send(planned) => planned,
        };
        let expected = record.as_ref().map(|record| record.version);
        let shown = shown.clone();
        let claimed = record
            .map_or_else(|| Entry::new(key), |record| record.value)
            .through(subject.event.source())
            .wanting(&wanted)
            .revising(shown);
        let progress = self
            .progressed(claimed, expected)
            .await
            .map_err(|reason| Claim::Done(stopped(reason)))?;
        Ok((planned, progress))
    }

    /// `entry` claimed by this run for its lease and written over the
    /// version `expected`, as the progress of the steps it takes.
    async fn progressed(&self, entry: Entry, expected: Option<Version>) -> Result<Progress, Stop> {
        let now = self.ports.clock.now();
        let claimed = entry.claimed_by(
            self.holder,
            now,
            now.checked_add(self.lease).unwrap_or(Timestamp::MAX),
        );
        match self
            .ports
            .store
            .ledger()
            .put_entry(&claimed, expected)
            .await
            .map_err(stored)?
        {
            Written::Written(version) => Ok(Progress {
                entry: claimed,
                version,
                landed: Vec::new(),
            }),
            Written::Conflict => Err(Stop::Store(
                "another run claimed the announcement first".to_owned(),
            )),
        }
    }

    /// Takes each of `planned` in turn, until one stops: then the steps that
    /// did not land, every step after it among them, and why.
    async fn taken(
        &self,
        planned: &[Planned],
        announcement: &mut Announcement,
        progress: &mut Progress,
    ) -> Option<Unlanded> {
        for (index, current) in planned.iter().enumerate() {
            if let Err((unlanded, reason)) = self.next(current, announcement, progress).await {
                let rest = planned.iter().skip(index + 1).map(|step| step.step.clone());
                return Some((unlanded.into_iter().chain(rest).collect(), reason));
            }
        }
        None
    }

    /// What the route did, once its announcement is released: stopped where
    /// `stop` names steps that did not land or the release failed, and sent
    /// otherwise.
    async fn released(&self, stop: Option<Unlanded>, mut progress: Progress) -> Outcome {
        progress.entry = progress.entry.clone().released();
        if stop.is_none() {
            progress.entry = progress.entry.clone().settled();
        }
        let released = self.write(&mut progress).await;
        match (stop, released) {
            (Some((remaining, reason)), _) => Outcome::Stopped {
                landed: progress.landed,
                remaining,
                reason,
            },
            (None, Err(reason)) => Outcome::Stopped {
                landed: progress.landed,
                remaining: Vec::new(),
                reason,
            },
            (None, Ok(())) => Outcome::Sent {
                steps: progress.landed,
            },
        }
    }
}

/// What a route's identity is suffixed with, keying a late Release it
/// posts anew apart from its tag's post.
const REPOSTED: &str = "#release";

/// The identity a late Release of `identity` is posted anew under, apart
/// from its tag's post.
pub(crate) fn reposted(identity: &Identity) -> Identity {
    Identity::new(format!("{}{REPOSTED}", identity.as_str()))
}

/// That a route posts its announcement anew under a key of its own.
struct Reposted;

/// Why a route claimed no steps of an announcement: it did something else,
/// or posts it anew, as `R` says.
enum Claim<R> {
    Done(Outcome),
    Reposted(R),
}

/// The projects whose subscribers `subject` mentions: each of its group's
/// members', or its event's.
fn projects(subject: Subject<'_>) -> Vec<&str> {
    match subject.group {
        Some(group) => group.events.iter().map(|event| event.project()).collect(),
        None => vec![subject.event.project()],
    }
}

/// Whether a delivery stands `state`: landed.
fn landed(state: Option<&State>) -> bool {
    matches!(state, Some(State::Landed { .. }))
}

/// The steps `entry` wants where a revision it brings its post to is under
/// way.
fn resumed(entry: &Entry) -> Option<Vec<Step>> {
    entry
        .wanted
        .clone()
        .filter(|wanted| wanted.iter().any(|step| matches!(step, Step::Edit { .. })))
}

/// A route stopped by `reason` before it landed or planned anything.
pub(crate) fn stopped(reason: Stop) -> Outcome {
    Outcome::Stopped {
        landed: Vec::new(),
        remaining: Vec::new(),
        reason,
    }
}

/// `event`, from `source`, sent to every route of `connected` that takes it,
/// each step once (ADR-0005). `run` names this run in the leases it takes.
pub async fn announce<S: Store, C: Clock, G: Signer + Random, H: Http>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    source: &SourceName,
    event: &Event,
    run: &str,
) -> Vec<Announced> {
    announce_within(
        config,
        connected,
        ports,
        source,
        event,
        Within::default(),
        run,
    )
    .await
}

/// The routes an event may reach beside what each route takes: those an
/// app may announce to, and those an owner's member names.
#[derive(Debug, Clone, Copy, Default)]
pub struct Within<'a> {
    /// The routes it may reach, where only some.
    pub routes: Option<&'a [RouteId]>,
    /// The routes the owner's member it is of names, where it is one's.
    pub reach: Option<&'a Reach>,
    /// The forge id of the owner's member it is of, where it is one's, so
    /// a route holding it for quiet hours reads the member's routes again
    /// when they end (ADR-0096).
    pub member: Option<&'a str>,
    /// Whether it comes from a route's quiet hours, which hold it no
    /// longer (ADR-0096).
    pub released: bool,
    /// The view it reports, where it is a report (ADR-0055).
    pub view: Option<Showing<'a>>,
    /// The routes that are or were sent its view's advisories section: a
    /// living post of one is deleted and posted anew where its destination
    /// keeps what an edit replaced, and what it did is sealed (ADR-0067).
    pub advised: &'a [RouteId],
}

impl<'a> Within<'a> {
    /// Within `routes` alone.
    #[must_use]
    pub const fn routes(routes: &'a [RouteId]) -> Self {
        Self {
            routes: Some(routes),
            reach: None,
            member: None,
            released: false,
            view: None,
            advised: &[],
        }
    }
}

/// How many of a run's routes or sources go at once: `width`, or one where
/// `store` writes one record at a time, so no write is refused for another
/// made at the same time.
pub(crate) fn at_once<S: Store>(store: &S, width: NonZeroUsize) -> NonZeroUsize {
    if store.writes_one_at_a_time() {
        NonZeroUsize::MIN
    } else {
        width
    }
}
