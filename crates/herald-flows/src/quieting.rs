//! What a route holds in its quiet hours, each event in a record of its
//! own due when they end, and what becomes of a held event that is edited
//! or withdrawn before then (ADR-0096).

use herald_core::{
    Event, HeldEvent, Hold, Identity, Pending, Quiet, QuietEdits, RouteId, SourceName, told_until,
};
use herald_ports::{Store, Versioned, Waiting, Written};
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::Signer;
use lunarlight_http::Http;

use crate::announce::{Outcome, Run, Stop, stopped, stored};
use crate::grouping::{bounded, fits};

mod released;

pub(crate) use released::released;

/// Why a withdrawn event a route held for its quiet hours is let go: it
/// was never announced.
const UNANNOUNCED: &str =
    "it was held for quiet hours and withdrawn before they ended, so nothing was announced";

/// The record a route keeps of `identity` held for its quiet hours.
pub(crate) fn hold_of(route: &RouteId, identity: &Identity) -> Hold {
    Hold::Quiet {
        route: route.clone(),
        identity: identity.clone(),
    }
}

/// What the route `run` announces on did with `event`, from `source` and
/// of the owner's member `member` where it is one's, under `quiet`, its
/// record kept within `most_record` bytes and written in at most `attempts`
/// tries: held where `quiet` holds it now, or where the route holds it
/// already, its record then taking it in place of what it held; none where
/// it goes through.
pub(crate) async fn held<S: Store, C: Clock, G: Signer, H: Http>(
    run: &Run<'_, S, C, G, H>,
    (quiet, most_record, attempts): (&Quiet, Option<usize>, usize),
    (source, member): (&SourceName, Option<&str>),
    event: &Event,
) -> Option<Outcome> {
    let route = &run.route.config.route.id;
    let hold = hold_of(route, event.identity());
    let waiting = run.ports.store.waiting();
    let joining = HeldEvent {
        source: source.clone(),
        member: member.map(ToOwned::to_owned),
        event: bounded(event, run.seen),
    };
    for _ in 0..attempts {
        let kept = match waiting.pending(&hold).await {
            Ok(kept) => kept,
            Err(error) => return Some(stopped(stored(error))),
        };
        let now = run.ports.clock.now();
        let (pending, expected) = match kept {
            Some(kept) => (
                Pending {
                    events: vec![joining.clone()],
                    ..kept.value
                },
                Some(kept.version),
            ),
            None => (opened(quiet, &hold, &joining, now)?, None),
        };
        if !fits(&pending, most_record) {
            return None;
        }
        match waiting.put_pending(&pending, expected).await {
            Err(error) => return Some(stopped(stored(error))),
            Ok(Written::Conflict) => {}
            Ok(Written::Written(_)) => {
                return Some(Outcome::Quieted {
                    until: pending.due,
                    told: told(quiet, pending.due),
                });
            }
        }
    }
    Some(stopped(Stop::Store(format!(
        "the record holding {} for quiet hours changed under each of {attempts} writes",
        event.identity().as_str()
    ))))
}

/// The record holding `first` from `now` until `quiet`'s hours end, where
/// they hold it now: none where `now` is outside them, the event is urgent,
/// or it edits a post the route made before and `quiet` sends
/// edits.
fn opened(quiet: &Quiet, hold: &Hold, first: &HeldEvent, now: Timestamp) -> Option<Pending> {
    let (due, _) = quiet.until(now)?;
    let edit_sent = first.event.edited() && quiet.edits == QuietEdits::Send;
    (quiet.holds(&first.event) && !edit_sent).then(|| Pending {
        hold: hold.clone(),
        events: vec![first.clone()],
        opened: now,
        due,
        closed: None,
        landed: false,
    })
}

/// `until` as the end of `quiet`'s hours is told: in the zone of the window
/// that ends then, or of its first window.
fn told(quiet: &Quiet, until: Timestamp) -> String {
    let before = until
        .checked_sub(jiff::SignedDuration::from_secs(1))
        .unwrap_or(until);
    let zone = quiet
        .until(before)
        .map(|(_, zone)| zone)
        .or_else(|| quiet.windows.first().map(|window| &window.zone))
        .cloned()
        .unwrap_or(jiff::tz::TimeZone::UTC);
    told_until(until, &zone)
}

/// What became of `event`, withdrawn, on `route` where the route held it
/// for its quiet hours: its record dropped, and the event let go where it
/// was never announced; none where the route held none of it, or held an
/// edit of a post it made, which is then withdrawn as any post is.
pub(crate) async fn withdrawn<S: Store>(
    store: &S,
    route: &RouteId,
    event: &Event,
) -> Option<Outcome> {
    let waiting = store.waiting()?;
    let hold = hold_of(route, event.identity());
    let kept: Versioned<Pending> = match waiting.pending(&hold).await {
        Ok(kept) => kept?,
        Err(error) => return Some(stopped(stored(error))),
    };
    if let Err(error) = waiting.drop_pending(&hold).await {
        return Some(stopped(stored(error)));
    }
    let edit = kept.value.events.iter().any(|held| held.event.edited());
    (!edit).then(|| Outcome::Skipped(UNANNOUNCED.to_owned()))
}

#[cfg(test)]
mod tests;
