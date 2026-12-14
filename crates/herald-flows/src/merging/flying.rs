//! The branch herald's own queue has one pull request of in flight: each
//! step leases it with compare-and-set after its gesture's record says the
//! step is being called and before the call, renews the lease while it
//! works and releases it once it settled, so of two runs reading the queue
//! at once only one steps a pull request of the branch, and a run that
//! stopped mid-step frees it once its lease ends (ADR-0087).

use std::pin::pin;
use std::sync::{Mutex, PoisonError};

use futures_util::future::{Either, select};
use herald_config::MergeQueue;
use herald_core::merging::{FLIGHT_RENEWED, Flight, FlightKey, GestureKey};
use herald_ports::{Actions, Version, Written};
use jiff::Timestamp;
use lunarlight_clock::{Clock, DynTimer};

/// Why no step is taken where another pull request of the branch holds
/// its lease.
pub const FLOWN: &str = "another pull request of the branch is in flight, its step's lease not ended yet, so no step was taken; the next run reads it afresh";

/// Why no step is taken where the branch could not be leased.
pub const UNCLAIMED: &str = "herald's record of the pull request in flight on the branch could not be read or written, or another run wrote it first, so no step was taken; the next run reads it afresh";

/// A branch a step leased, and the version its record was written at.
#[derive(Debug)]
pub(super) struct Lease {
    flight: Flight,
    version: Version,
}

/// The branch of `queue` leased for the gesture `gesture` as of `now`, in
/// `store`, where no other gesture's lease of it holds.
///
/// # Errors
///
/// [`FLOWN`] where another gesture's lease holds the branch, and
/// [`UNCLAIMED`] where its record could not be read or written, or another
/// run wrote it first.
pub(super) async fn claimed<A: Actions>(
    store: &A,
    queue: &MergeQueue,
    gesture: &GestureKey,
    now: Timestamp,
) -> Result<Lease, &'static str> {
    let key = FlightKey {
        api: queue.forge.api.clone(),
        repository: queue.forge.repository.clone(),
        branch: queue.branch.clone(),
    };
    let kept = store.flight(&key).await.map_err(|_| UNCLAIMED)?;
    if kept
        .as_ref()
        .is_some_and(|kept| kept.value.holds(gesture, now))
    {
        return Err(FLOWN);
    }
    let flight = Flight::leased(key, gesture.clone(), now);
    match store
        .put_flight(&flight, kept.map(|kept| kept.version))
        .await
    {
        Ok(Written::Written(version)) => Ok(Lease { flight, version }),
        Ok(Written::Conflict) | Err(_) => Err(UNCLAIMED),
    }
}

/// `work` done while `lease` is renewed in `store` every
/// [`FLIGHT_RENEWED`], waiting with `timer` and reading the time from
/// `clock`, and the lease released once `work` is done. Renewing stops
/// where a renewal is not written, and `work` goes on.
pub(super) async fn leased<A: Actions, C: Clock, T>(
    store: &A,
    (timer, clock): (&dyn DynTimer, &C),
    lease: Lease,
    work: impl Future<Output = T>,
) -> T {
    let held = Mutex::new(lease);
    let renewing = async {
        loop {
            timer.sleep_boxed(FLIGHT_RENEWED.unsigned_abs()).await;
            let (flight, version) = {
                let lease = held.lock().unwrap_or_else(PoisonError::into_inner);
                (lease.flight.clone().renewed(clock.now()), lease.version)
            };
            let Ok(Written::Written(version)) = store.put_flight(&flight, Some(version)).await
            else {
                return;
            };
            *held.lock().unwrap_or_else(PoisonError::into_inner) = Lease { flight, version };
        }
    };
    let done = match select(pin!(work), pin!(renewing)).await {
        Either::Left((done, _)) => done,
        Either::Right(((), work)) => work.await,
    };
    let lease = held.into_inner().unwrap_or_else(PoisonError::into_inner);
    let released = lease.flight.released(clock.now());
    drop(store.put_flight(&released, Some(lease.version)).await);
    done
}
