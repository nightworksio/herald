//! GitLab's merge trains: where each open merge request of a project
//! stands in its target branch's train (ADR-0078).

use std::collections::BTreeMap;

use herald_core::status::FORBIDDEN;
use herald_core::{Pull, QueueEntry, QueueState};
use herald_kinds::Unpolled;
use herald_wire::SourceError;
use lunarlight_http::DynHttp;

use super::PAGE;
use crate::Token;
use crate::asked::{Unasked, found, needed};
use crate::forge::Origin;

/// What a project's merge trains are read as.
pub(crate) const WHAT: &str = "merge train listing";

/// The state GitLab's train car `status` is.
fn state(status: &str) -> QueueState {
    match status {
        "fresh" => QueueState::Checking,
        "merging" => QueueState::Merging,
        _ => QueueState::Queued,
    }
}

/// Each merge request `cars` names, by its number, with its entry: its
/// place in its target branch's train, counting from 1, its state and when
/// it joined.
fn cars(cars: &[lunarlight_forge::QueueEntry]) -> Result<BTreeMap<u64, QueueEntry>, SourceError> {
    let mut places: BTreeMap<&str, u64> = BTreeMap::new();
    let mut entries = BTreeMap::new();
    for car in cars {
        let place = places.entry(needed(WHAT, car.branch())?).or_default();
        *place += 1;
        let entry = QueueEntry {
            position: Some(*place),
            state: state(car.said()),
            since: Some(car.queued()),
            estimate: None,
            left: None,
            entered_by: None,
        };
        entries.insert(car.number(), entry);
    }
    Ok(entries)
}

/// The merge train entries of the project `origin` names, the first
/// [`PAGE`] to join, read with `token`: none where GitLab refuses the read
/// other than for its rate limit, as it does without Premium or the
/// permission to read them.
///
/// # Errors
///
/// Where the request could not be made or answered, its rate limit was
/// reached, or the answer could not be read.
async fn entries(
    http: &(dyn DynHttp + '_),
    (origin, token): (&Origin, Option<&Token>),
) -> Result<BTreeMap<u64, QueueEntry>, Unpolled> {
    let asked = origin.paged(token, PAGE)?.merge_trains();
    match found(http, WHAT, asked).await {
        Err(Unasked::Unread(SourceError::Answered {
            status: FORBIDDEN, ..
        })) => Ok(BTreeMap::new()),
        listed => cars(listed?.items()).map_err(Unpolled::unreadable),
    }
}

/// `pulls`, each of the project `origin` names, with its merge train
/// entry where it rides a train.
///
/// # Errors
///
/// As [`entries`].
pub(crate) async fn trained<'p>(
    http: &(dyn DynHttp + '_),
    (origin, token): (&Origin, Option<&Token>),
    pulls: impl IntoIterator<Item = &'p mut Pull>,
) -> Result<(), Unpolled> {
    let mut entries = entries(http, (origin, token)).await?;
    for pull in pulls {
        pull.queue = entries.remove(&pull.number);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
