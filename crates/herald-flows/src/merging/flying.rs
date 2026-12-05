//! The branch herald's own queue has one pull request of in flight: each
//! step claims it with compare-and-set after its gesture's record says the
//! step is being called and before the call, so of two runs reading the
//! queue at once only one steps a pull request of the branch (ADR-0087).

use herald_config::MergeQueue;
use herald_core::merging::{Flight, FlightKey, GestureKey};
use herald_ports::{Actions, Written};
use jiff::Timestamp;

/// Why no step is taken where another pull request of the branch has a
/// step whose end is not known yet.
pub const FLOWN: &str = "another pull request of the branch is in flight, its step's end not known yet, so no step was taken; the next run reads it afresh";

/// Why no step is taken where the branch could not be claimed.
pub const UNCLAIMED: &str = "herald's record of the pull request in flight on the branch could not be read or written, or another run wrote it first, so no step was taken; the next run reads it afresh";

/// The branch of `queue` claimed for the gesture `gesture` as of `now`,
/// in `store`: where its record names another gesture, only once that
/// gesture's record shows no step whose end is not known, called less than
/// the queue's `wait` ago.
///
/// # Errors
///
/// [`FLOWN`] where another gesture holds the branch, and [`UNCLAIMED`]
/// where a record could not be read or written, or another run wrote the
/// branch's first.
pub(super) async fn claimed<A: Actions>(
    store: &A,
    queue: &MergeQueue,
    gesture: &GestureKey,
    now: Timestamp,
) -> Result<(), &'static str> {
    let key = FlightKey {
        api: queue.forge.api.clone(),
        repository: queue.forge.repository.clone(),
        branch: queue.branch.clone(),
    };
    let kept = store.flight(&key).await.map_err(|_| UNCLAIMED)?;
    if let Some(kept) = kept.as_ref().filter(|kept| kept.value.gesture != *gesture) {
        match store.gesture(&kept.value.gesture).await {
            Ok(Some(holder)) if Flight::holds(&holder.value, (now, queue.wait)) => {
                return Err(FLOWN);
            }
            Ok(_) => {}
            Err(_) => return Err(UNCLAIMED),
        }
    }
    let flight = Flight {
        key,
        gesture: gesture.clone(),
        at: now,
    };
    match store
        .put_flight(&flight, kept.map(|kept| kept.version))
        .await
    {
        Ok(Written::Written(_)) => Ok(()),
        Ok(Written::Conflict) | Err(_) => Err(UNCLAIMED),
    }
}
