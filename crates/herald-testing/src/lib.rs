//! What herald's tests share: a fake of every port, the `Http` that replays
//! recorded fixtures and the recorder that makes them, the sample every
//! destination's fixtures announce, and the conformance suites every store,
//! keyring, key-value store and database passes (ADR-0001, ADR-0008).
//!
//! It is a dev-dependency only.

#![allow(
    clippy::unused_async_trait_impl,
    reason = "a fake answers at once, and is written as the async trait it fakes"
)]

mod audit;
mod clock;
mod conformance;
mod crypto;
mod fixture;
mod http;
mod kv;
mod markers;
mod once;
mod requested;
pub mod sample;
mod scrub;
mod secrets;
mod socket;
mod sql;
mod store;
mod stream;
mod timer;

use std::sync::{Mutex, MutexGuard, PoisonError};

pub use audit::credentials;
pub use clock::FakeClock;
pub use conformance::{
    Failure, keyring_conformance, kv_conformance, sql_conformance, store_conformance,
};
pub use crypto::{
    FakeMacs, FakeSigner, FakeVerifier, ed25519_key, ed25519_pem, fake_ed25519, fake_mac, rsa_der,
    rsa_key, rsa_pem,
};
pub use fixture::{Answer, Exchange, Fixture, Recorded, Recorder, Replay};
pub use http::{
    ELSEWHERE, ScriptedHttp, UNSCRIPTED, form, late, timed_out, unanswered, unscripted,
};
pub use kv::FakeKv;
pub use markers::FakeMarkers;
pub use once::tried_once;
pub use requested::{Requested, path_of, requested, undeclared, unwritten};
pub use scrub::{Ids, Scrub};
pub use secrets::FakeSecrets;
pub use socket::{ScriptedSocket, ScriptedSockets};
pub use sql::ScriptedSql;
pub use store::FakeStore;
pub use stream::ScriptedStreams;
pub use timer::FakeTimer;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
