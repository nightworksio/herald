//! A step's lease of its branch: refused while another gesture's holds,
//! taken over once it ended, renewed while the step works, and released
//! once the step is done.

use std::pin::Pin;
use std::task::{Context, Poll};

use herald_core::merging::{FLIGHT_LEASE, FLIGHT_RENEWED, Flight, FlightKey, GestureKey, Made};
use herald_testing::{FakeClock, FakeStore};
use jiff::Timestamp;
use lunarlight_clock::Timer;

use super::super::flying::{FLOWN, claimed, leased};
use super::*;

const START: Timestamp = Timestamp::constant(1_793_448_000, 0);

/// A future pending once, which wakes itself.
struct Yield(bool);

impl Future for Yield {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

/// A timer whose every wait moves `clock` on by its length and pends
/// once.
struct Ticking<'a>(&'a FakeClock);

impl Timer for Ticking<'_> {
    fn sleep(&self, duration: std::time::Duration) -> impl Future<Output = ()> + Send {
        self.0.advance(SignedDuration::try_from(duration).unwrap());
        Yield(false)
    }
}

fn branch() -> FlightKey {
    FlightKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
        branch: "main".to_owned(),
    }
}

fn gesture(number: u64) -> GestureKey {
    GestureKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
        number,
        gesture: number,
        made: Made::Forge,
    }
}

/// The branch's record in `store`.
fn kept(store: &FakeStore) -> Flight {
    pollster::block_on(store.flight(&branch()))
        .unwrap()
        .unwrap()
        .value
}

/// A step's work in `store`: the branch taken over by `taken` where that
/// is some, six yields, and the end of the lease the branch's record then
/// holds.
async fn working(store: &FakeStore, taken: Option<&Flight>) -> Timestamp {
    if let Some(taken) = taken {
        let at = store.flight(&branch()).await.unwrap().unwrap().version;
        store.put_flight(taken, Some(at)).await.unwrap();
    }
    for _ in 0..6 {
        Yield(false).await;
    }
    store.flight(&branch()).await.unwrap().unwrap().value.until
}

#[test]
fn another_gesture_s_lease_keeps_the_branch_until_it_ends_and_is_then_taken_over() {
    let store = FakeStore::default();
    let queue = queue(Runs::Herald);
    let other = Flight::leased(branch(), gesture(8), START);
    pollster::block_on(store.put_flight(&other, None)).unwrap();
    let within = START
        .checked_add(FLIGHT_LEASE - SignedDuration::from_secs(1))
        .unwrap();
    assert_eq!(
        pollster::block_on(claimed(&store, &queue, &gesture(7), within)).err(),
        Some(FLOWN)
    );
    assert!(pollster::block_on(claimed(&store, &queue, &gesture(8), within)).is_ok());
    let ended = within.checked_add(FLIGHT_LEASE).unwrap();
    assert!(pollster::block_on(claimed(&store, &queue, &gesture(7), ended)).is_ok());
    assert_eq!(kept(&store), Flight::leased(branch(), gesture(7), ended));
}

#[test]
fn a_step_renews_its_lease_while_it_works_and_releases_it_once_done() {
    let store = FakeStore::default();
    let clock = FakeClock::at(START);
    let timer = Ticking(&clock);
    let lease =
        pollster::block_on(claimed(&store, &queue(Runs::Herald), &gesture(7), START)).unwrap();
    let renewed = pollster::block_on(leased(
        &store,
        (&timer, &clock),
        lease,
        working(&store, None),
    ));
    assert!(
        renewed > START.checked_add(FLIGHT_LEASE).unwrap(),
        "{renewed}"
    );
    assert!(clock.now() >= START.checked_add(FLIGHT_RENEWED).unwrap());
    let released = kept(&store);
    assert_eq!(
        (released.gesture, released.until),
        (gesture(7), clock.now())
    );
    assert!(
        pollster::block_on(claimed(
            &store,
            &queue(Runs::Herald),
            &gesture(8),
            clock.now()
        ))
        .is_ok()
    );
}

#[test]
fn a_lease_another_run_took_over_is_neither_renewed_nor_released() {
    let store = FakeStore::default();
    let clock = FakeClock::at(START);
    let timer = Ticking(&clock);
    let lease =
        pollster::block_on(claimed(&store, &queue(Runs::Herald), &gesture(7), START)).unwrap();
    let taken = Flight::leased(branch(), gesture(8), START);
    let until = pollster::block_on(leased(
        &store,
        (&timer, &clock),
        lease,
        working(&store, Some(&taken)),
    ));
    assert_eq!(
        (kept(&store), until),
        (taken, START.checked_add(FLIGHT_LEASE).unwrap())
    );
}
