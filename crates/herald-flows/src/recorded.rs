//! What a run did, kept in the activity record of its UTC day: each event
//! announced and what each route did with it, each press of a button that
//! acts, and how many inbound requests were refused before they were read
//! (ADR-0099). A run gathers its entries and writes each day's record once,
//! at its end or where it stops at its deadline (ADR-0133).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use herald_config::Config;
use herald_core::{
    ActivityDay, Audited, Event, Halted, Happened, Happening, OfRepository, Routed, Routing,
    RunKind, SourceName, Unadmitted, Visibility, utc_day,
};
use herald_ports::{Activity, Store, Versioned, Written};
use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;

use crate::announce::{Announced, Outcome, Ports, Stop};
use crate::verification::Rejected;

/// The first reason an entry of a run could not be kept, known to every
/// clone, taken once so a run's output and log say it once.
#[derive(Debug, Clone, Default)]
pub struct Missed(Arc<Mutex<Option<String>>>);

impl Missed {
    /// `why` an entry could not be kept, where no earlier reason is untaken.
    pub fn missed(&self, why: String) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert(why);
    }

    /// The reason an entry could not be kept since it was last asked.
    #[must_use]
    pub fn taken(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The entries a run made, known to every clone, held until the run writes
/// them (ADR-0133).
#[derive(Debug, Clone, Default)]
pub struct Entries(Arc<Mutex<Vec<Happened>>>);

impl Entries {
    fn gathered(&self, entry: Happened) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(entry);
    }

    fn taken(&self) -> Vec<Happened> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The requests refused for each reason at each place, counted until they
/// are written, known to every clone: so a flood of refused requests
/// writes the store at most once each `[store] activity.refusals_every`
/// (ADR-0104).
#[derive(Debug, Clone, Default)]
pub struct RefusalCounts(Arc<Mutex<BTreeMap<(String, Unadmitted), Unwritten>>>);

#[derive(Debug, Clone, Copy, Default)]
struct Unwritten {
    count: u64,
    written: Option<Timestamp>,
}

impl RefusalCounts {
    /// One more request to `to` refused for `why` at `now`, and how many
    /// are to be written now: all those counted, where none were written in
    /// the last `every`.
    fn due(
        &self,
        (to, why): (&str, Unadmitted),
        (now, every): (Timestamp, SignedDuration),
    ) -> Option<u64> {
        let mut counted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let unwritten = counted.entry((to.to_owned(), why)).or_default();
        unwritten.count = unwritten.count.saturating_add(1);
        let due = unwritten
            .written
            .is_none_or(|written| now.duration_since(written) >= every);
        due.then(|| {
            unwritten.written = Some(now);
            std::mem::take(&mut unwritten.count)
        })
    }
}

/// The run a run's entries are kept as, what holds them until they are
/// written, what hears an entry that could not be kept, and what counts the
/// requests it refused.
#[derive(Debug, Clone, Copy)]
pub struct Recorded<'a> {
    /// The run.
    pub run: RunKind,
    /// What holds its entries until they are written.
    pub entries: &'a Entries,
    /// What hears an entry that could not be kept.
    pub missed: &'a Missed,
    /// What counts the requests refused until they are written.
    pub refusing: &'a RefusalCounts,
}

/// `did` gathered with the run's other entries, written by
/// [`entries_kept`]; nothing where the run keeps no entry.
pub(crate) fn recorded<S, C: Clock, G>(ports: &Ports<'_, S, C, G>, did: Happening) {
    let Some(recorded) = ports.recorded else {
        return;
    };
    recorded.entries.gathered(Happened {
        at: ports.clock.now(),
        run: recorded.run,
        did,
    });
}

/// Every entry the run of `ports` gathered and has not written, each kept
/// in the record of the UTC day it falls on, each day's record read and
/// written once with compare-and-set as often as `[store] attempts` says.
/// None is kept where the config turns the record off or the store keeps
/// none. An entry that could not be kept is heard by the run's [`Missed`].
pub async fn entries_kept<S: Store, C: Clock, G>(config: &Config, ports: &Ports<'_, S, C, G>) {
    let Some(recorded) = ports.recorded else {
        return;
    };
    let entries = recorded.entries.taken();
    let (Some(bounds), Some(activity)) = (config.retention.activity, ports.store.activity()) else {
        return;
    };
    let mut days: BTreeMap<String, Vec<Happened>> = BTreeMap::new();
    for entry in entries {
        days.entry(utc_day(entry.at)).or_default().push(entry);
    }
    let room = config.store.most_record();
    for (day, entries) in days {
        let fresh = ActivityDay {
            day,
            ..ActivityDay::default()
        };
        let kept = kept(activity, fresh, config.attempts.get(), |day| {
            for entry in &entries {
                day.record(entry.clone(), bounds.most, room);
            }
        });
        if let Err(why) = kept.await {
            recorded.missed.missed(why);
        }
    }
}

/// The record of the day `fresh` is, as `change` changes it, `fresh`
/// where none is kept, written with compare-and-set within `attempts`.
async fn kept<A: Activity>(
    activity: &A,
    fresh: ActivityDay,
    attempts: usize,
    change: impl Fn(&mut ActivityDay),
) -> Result<(), String> {
    for _ in 0..attempts {
        let kept: Option<Versioned<ActivityDay>> = activity
            .activity_day(&fresh.day)
            .await
            .map_err(|error| error.to_string())?;
        let expected = kept.as_ref().map(|kept| kept.version);
        let mut day = kept.map_or_else(|| fresh.clone(), |kept| kept.value);
        change(&mut day);
        match activity.put_activity_day(&day, expected).await {
            Ok(Written::Written(_)) => return Ok(()),
            Ok(Written::Conflict) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("the day's activity record kept changing".to_owned())
}

/// `event`, from `source`, which `visibility` says who may see, kept with
/// what each route did with it.
pub(crate) fn announced<S, C: Clock, G>(
    ports: &Ports<'_, S, C, G>,
    (source, event, visibility): (&SourceName, &Event, Option<Visibility>),
    announced: &[Announced],
) {
    let did = Happening::Event {
        source: source.as_str().to_owned(),
        identity: event.identity().as_str().to_owned(),
        kind: event.kind().as_str().to_owned(),
        project: event.project().to_owned(),
        visibility,
        origin: event.origin().map(OfRepository::of),
        routes: announced.iter().map(routed).collect(),
    };
    recorded(ports, did);
}

fn routed(announced: &Announced) -> Routed {
    let counted = |steps: usize| u32::try_from(steps).unwrap_or(u32::MAX);
    let (outcome, steps) = match &announced.outcome {
        Outcome::Sent { steps } => (Routing::Sent, counted(steps.len())),
        Outcome::AlreadyAnnounced => (Routing::Already, 0),
        Outcome::Unedited => (Routing::Unedited, 0),
        Outcome::Skipped(why) => (
            Routing::Skipped {
                why: Audited::named(why),
            },
            0,
        ),
        Outcome::Gathered { due, .. } => (Routing::Gathered { due: *due }, 0),
        Outcome::Held { until, .. } => (Routing::Held { until: *until }, 0),
        Outcome::Quieted { until, .. } => (Routing::Quieted { until: *until }, 0),
        Outcome::Sealed { stopped } => (Routing::Sealed { stopped: *stopped }, 0),
        Outcome::Stopped { landed, reason, .. } => (
            Routing::Stopped {
                reason: halted(reason),
            },
            counted(landed.len()),
        ),
    };
    Routed {
        route: announced.route.as_str().to_owned(),
        outcome,
        steps,
    }
}

const fn halted(stop: &Stop) -> Halted {
    match stop {
        Stop::RetryAfter(_) => Halted::RetryAfter,
        Stop::Refused(_) => Halted::Refused,
        Stop::Unreachable(_) => Halted::Unreachable,
        Stop::Unread(_) => Halted::Unread,
        Stop::Store(_) => Halted::Store,
        Stop::Template(_) => Halted::Template,
        Stop::Marker(_) => Halted::Marker,
        Stop::Offer(_) => Halted::Offer,
        Stop::Proof(_) => Halted::Proof,
        Stop::Source(_) | Stop::Denied(..) => Halted::Source,
        Stop::RateLimited(_) => Halted::RateLimited,
        Stop::Limit(_) => Halted::Limit,
    }
}

/// `rejected`, a request sent to `to`, counted where it is refused for its
/// signature or as a replay, and those counted written where they are due:
/// apart from the day's entries, by the config's name of where it was sent
/// and why alone, never what it carried.
pub(crate) async fn refused<S: Store, C: Clock, G>(
    config: &Config,
    ports: &Ports<'_, S, C, G>,
    to: &str,
    rejected: &Rejected,
) {
    let why = match rejected {
        Rejected::Forged => Unadmitted::Unverified,
        Rejected::Replayed => Unadmitted::Replay,
        _ => return,
    };
    let (Some(recorded), Some(bounds), Some(activity)) = (
        ports.recorded,
        config.retention.activity,
        ports.store.activity(),
    ) else {
        return;
    };
    let at = ports.clock.now();
    let to = Audited::named(to);
    let Some(count) = recorded
        .refusing
        .due((&to, why), (at, bounds.refusals_every))
    else {
        return;
    };
    let kept = kept(
        activity,
        ActivityDay::of(at),
        config.attempts.get(),
        |day| {
            day.refusing((&to, why), count, at);
        },
    );
    if let Err(unkept) = kept.await {
        recorded.missed.missed(unkept);
    }
}

#[cfg(test)]
mod tests;
