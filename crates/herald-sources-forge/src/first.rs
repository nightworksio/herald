//! The signals a poll of a repository asks for the first time, whose
//! events announce as a new source's do (ADR-0127).

use herald_core::{Cursor, Event, Polled, Signal};

use crate::Signals;

/// Whether `cursor` keeps what a poll of `signal` leaves: the validators of
/// its listing, or for the releases those of their listing or the digests
/// of those it watches; nothing for the deployments, which no poll reads.
fn kept(cursor: &Cursor, signal: Signal) -> bool {
    match signal {
        Signal::Release => {
            cursor.etag.is_some() || cursor.last_modified.is_some() || !cursor.notes.is_empty()
        }
        Signal::Tag | Signal::Package => cursor.validators(signal).is_some(),
        Signal::Run => crate::runs::kept(cursor),
        Signal::Alert => crate::alerts::kept(cursor),
        Signal::PullRequest => cursor.listings.contains_key(crate::pulls::KEPT),
        Signal::Issue => cursor.listings.contains_key(crate::issues::KEPT),
        Signal::Milestone => crate::milestones::kept(cursor),
        Signal::Deployment => false,
    }
}

/// Whether `cursor` has polled `signal`, of which a poll found what
/// `found` holds: it names the signal among those its polls asked; or,
/// naming none as a cursor written before it kept them, the poll found
/// nothing of the signal, or the cursor keeps what a poll of it leaves,
/// or has seen something of it the poll found.
fn polled_before(cursor: &Cursor, signal: Signal, found: &[Event]) -> bool {
    if !cursor.polled.is_empty() {
        return cursor.polled.contains(&signal);
    }
    let mut of = found
        .iter()
        .filter(|event| event.signal() == Some(signal))
        .peekable();
    of.peek().is_none() || kept(cursor, signal) || of.any(|event| !cursor.unseen(event))
}

/// `polled`, what a poll of `signals` since `cursor` found, with the
/// signals it asked, and those of them it asked for the first time:
/// every one where there is no cursor, and otherwise each `cursor` has
/// not polled.
pub(crate) fn signalled(mut polled: Polled, cursor: Option<&Cursor>, signals: &Signals) -> Polled {
    polled.begun = signals
        .taken
        .iter()
        .copied()
        .filter(|signal| {
            cursor.is_none_or(|cursor| !polled_before(cursor, *signal, &polled.events))
        })
        .collect();
    polled.asked.clone_from(&signals.taken);
    polled
}

/// [`signalled`], for an owner's member polled together with the others
/// over GraphQL, whose cursor keeps no validators of its releases: one
/// naming no signal, written before cursors kept them, has polled the
/// releases (ADR-0127).
pub(crate) fn signalled_together(
    polled: Polled,
    cursor: Option<&Cursor>,
    signals: &Signals,
) -> Polled {
    let mut polled = signalled(polled, cursor, signals);
    if cursor.is_some_and(|cursor| cursor.polled.is_empty()) {
        polled.begun.remove(&Signal::Release);
    }
    polled
}

#[cfg(test)]
mod tests;
