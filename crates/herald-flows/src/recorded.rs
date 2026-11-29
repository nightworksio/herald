//! What a run did, kept in the activity record of its UTC day: each event
//! announced and what each route did with it, each press of a button that
//! acts and each inbound request refused before it was read (ADR-0099).

use std::sync::{Arc, Mutex, PoisonError};

use herald_config::Config;
use herald_core::{
    ActivityDay, Audited, Event, Halted, Happened, Happening, Routed, Routing, RunKind, SourceName,
    Unadmitted, Visibility,
};
use herald_ports::{Activity, Clock, Store, Versioned, Written};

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

/// The run a run's entries are kept as, and what hears an entry that
/// could not be kept.
#[derive(Debug, Clone, Copy)]
pub struct Recorded<'a> {
    /// The run.
    pub run: RunKind,
    /// What hears an entry that could not be kept.
    pub missed: &'a Missed,
}

/// `did` kept in the day's activity record, read and written with
/// compare-and-set as often as `[run] attempts` says; nothing where the run
/// keeps no entry, the config turns the record off or the store keeps none.
/// An entry that could not be kept is heard by the run's [`Missed`].
pub(crate) async fn recorded<S: Store, C: Clock, G>(
    config: &Config,
    ports: &Ports<'_, S, C, G>,
    did: Happening,
) {
    let (Some(recorded), Some(bounds), Some(activity)) = (
        ports.recorded,
        config.retention.activity,
        ports.store.activity(),
    ) else {
        return;
    };
    let at = ports.clock.now();
    let entry = Happened {
        at,
        run: recorded.run,
        did,
    };
    let bound = (bounds.most, config.store.most_record());
    if let Err(why) = kept(activity, entry, bound, config.attempts.get()).await {
        recorded.missed.missed(why);
    }
}

async fn kept<A: Activity>(
    activity: &A,
    entry: Happened,
    (most, room): (usize, Option<usize>),
    attempts: usize,
) -> Result<(), String> {
    let fresh = ActivityDay::of(entry.at);
    for _ in 0..attempts {
        let kept: Option<Versioned<ActivityDay>> = activity
            .activity_day(&fresh.day)
            .await
            .map_err(|error| error.to_string())?;
        let expected = kept.as_ref().map(|kept| kept.version);
        let mut day = kept.map_or_else(|| fresh.clone(), |kept| kept.value);
        day.record(entry.clone(), most, room);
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
pub(crate) async fn announced<S: Store, C: Clock, G>(
    config: &Config,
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
        routes: announced.iter().map(routed).collect(),
    };
    recorded(config, ports, did).await;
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
        Stop::Source(_) => Halted::Source,
        Stop::RateLimited(_) => Halted::RateLimited,
        Stop::Limit(_) => Halted::Limit,
    }
}

/// `rejected`, a request sent to `to`, kept where it is refused for its
/// signature or as a replay.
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
    let to = Audited::named(to);
    recorded(config, ports, Happening::Refused { to, why }).await;
}

#[cfg(test)]
mod tests;
