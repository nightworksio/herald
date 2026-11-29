//! The store kept over an in-memory backend, through the conformance suite
//! every store passes, and through the races and corruption a backend meets.

#![allow(
    clippy::unused_async_trait_impl,
    reason = "the fake answers at once, and is written as the async trait it fakes"
)]

use std::collections::BTreeMap;
use std::sync::Mutex;

use herald_core::{DestinationName, Entry, Identity, Key, RouteId, Subscription};
use herald_ports::{
    Announcements, Deliveries, Heard, Ledger, Pins, RecordOptions, Schedules, Store, StoreError,
    Subscriptions, Touched, Version, Written,
};
use herald_records::{Blob, RecordBackend, RecordStore, Wrote};
use herald_testing::store_conformance;

const APP: &str = "app";

#[derive(Debug, Default)]
struct Memory {
    files: Mutex<BTreeMap<String, (u64, Vec<u8>)>>,
    made: Mutex<u64>,
    races: Mutex<u32>,
    listed: Vec<String>,
    one_at_a_time: bool,
}

impl Memory {
    fn racing(races: u32) -> Self {
        Self {
            races: Mutex::new(races),
            ..Self::default()
        }
    }

    fn raced(&self) -> bool {
        let mut races = self.races.lock().unwrap();
        if *races == 0 {
            return false;
        }
        *races -= 1;
        true
    }

    fn holding(path: &str, bytes: &[u8]) -> Self {
        let memory = Self::default();
        memory
            .files
            .lock()
            .unwrap()
            .insert(path.to_owned(), (1, bytes.to_vec()));
        memory
    }
}

impl RecordBackend for Memory {
    fn one_at_a_time(&self) -> bool {
        self.one_at_a_time
    }

    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        Ok(self
            .files
            .lock()
            .unwrap()
            .get(path)
            .map(|(token, bytes)| Blob {
                token: token.to_string(),
                bytes: bytes.clone(),
            }))
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let mut found: Vec<String> = self
            .files
            .lock()
            .unwrap()
            .keys()
            .filter(|path| path.starts_with(&format!("{directory}/")))
            .cloned()
            .collect();
        found.extend(self.listed.iter().cloned());
        Ok(found)
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        if self.raced() {
            return Ok(Wrote::Conflict);
        }
        let mut files = self.files.lock().unwrap();
        let current = files.get(path).map(|(token, _)| token.to_string());
        if current.as_deref() != replacing {
            return Ok(Wrote::Conflict);
        }
        let mut made = self.made.lock().unwrap();
        *made += 1;
        files.insert(path.to_owned(), (*made + 100, bytes.to_vec()));
        Ok(Wrote::Written)
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        if self.raced() {
            return Ok(Wrote::Conflict);
        }
        let mut files = self.files.lock().unwrap();
        match files.get(path) {
            Some((token, _)) if token.to_string() != replacing => Ok(Wrote::Conflict),
            _ => {
                files.remove(path);
                Ok(Wrote::Written)
            }
        }
    }
}

fn key() -> Key {
    Key::derive(&RouteId::new("r"), &Identity::new("i"))
}

#[test]
fn the_store_passes_the_conformance_suite() {
    assert_eq!(
        pollster::block_on(store_conformance(&RecordStore::new(Memory::default()))),
        Ok(())
    );
}

#[test]
fn the_store_answers_every_kind_itself_and_drops_the_kinds_it_is_told_not_to_keep() {
    let store = RecordStore::new(Memory::default());
    let itself = |answered: Option<&RecordStore<Memory>>| {
        answered.is_some_and(|kept| std::ptr::eq(kept, &raw const store))
    };
    assert!(itself(store.ledger()));
    assert!(itself(store.cursors()));
    assert!(itself(store.schedules()));
    assert!(itself(store.subscriptions()));
    assert!(itself(store.pins()));
    assert!(itself(store.deliveries()));
    assert!(itself(store.notes()));
    assert!(itself(store.announcements()));
    assert!(itself(store.inboxes()));
    let bare = RecordStore::new(Memory::default()).keeping(|_| false);
    assert!(bare.ledger().is_some() && bare.cursors().is_some());
    assert!(bare.schedules().is_some() && bare.deliveries().is_some());
    assert!(bare.subscriptions().is_none() && bare.inboxes().is_none());
    assert!(bare.pins().is_none() && bare.notes().is_none());
    assert!(bare.positions().is_some());
    assert!(bare.waiting().is_some());
    assert!(!bare.writes_one_at_a_time());
    let serial = RecordStore::new(Memory {
        one_at_a_time: true,
        ..Memory::default()
    });
    assert!(serial.writes_one_at_a_time());
    assert!(bare.announcements().is_none());
}

#[test]
fn each_write_of_a_record_counts_its_version_up_by_one() {
    let store = RecordStore::new(Memory::default());
    let entry = Entry::new(key());
    let versions: Vec<_> = [None, Some(1), Some(2)]
        .into_iter()
        .map(|expected| pollster::block_on(store.put_entry(&entry, expected.map(Version))))
        .collect();
    assert_eq!(
        versions,
        [1, 2, 3].map(|version| Ok(Written::Written(Version(version))))
    );
    let pin = pollster::block_on(store.put_pinned(&RouteId::new("r"), "1"));
    assert_eq!(pin, Ok(()));
    pollster::block_on(store.put_pinned(&RouteId::new("r"), "2")).unwrap();
    assert_eq!(
        pollster::block_on(store.pinned(&RouteId::new("r"))),
        Ok(Some("2".to_owned()))
    );
}

#[test]
fn a_store_tries_a_write_that_lost_a_race_as_many_times_as_its_options_say() {
    let entry = Entry::new(key());
    let options = |attempts| RecordOptions {
        attempts: herald_core::Attempts::new(attempts).unwrap(),
        ..RecordOptions::default()
    };
    let once = RecordStore::new(Memory::racing(1)).with(options(1));
    assert_eq!(
        pollster::block_on(once.put_entry(&entry, None)),
        Ok(Written::Conflict)
    );
    let five = RecordStore::new(Memory::racing(4)).with(options(5));
    assert_eq!(
        pollster::block_on(five.put_entry(&entry, None)),
        Ok(Written::Written(Version(1)))
    );
}

#[test]
fn a_store_s_options_hear_each_read_and_write_by_the_kind_of_record_it_is_of() {
    let heard = Heard::hearing(herald_testing::FakeClock::at(jiff::Timestamp::UNIX_EPOCH));
    heard.keeping("memory");
    let store = RecordStore::new(Memory::default()).with(RecordOptions {
        heard: heard.clone(),
        ..RecordOptions::default()
    });
    let subscription = Subscription {
        destination: DestinationName::new("slack"),
        project: "p".to_owned(),
        subscriber: "u".to_owned(),
        inbox: None,
        pending: None,
    };
    pollster::block_on(async {
        store.subscribe(&subscription).await.unwrap();
        assert_eq!(
            store
                .subscribers(&subscription.destination, "p")
                .await
                .unwrap()
                .len(),
            1
        );
        store.unsubscribe(&subscription).await.unwrap();
        assert_eq!(store.pinned(&RouteId::new("r")).await, Ok(None));
    });
    let stored = heard.stored().unwrap();
    assert_eq!(stored.store, "memory");
    assert_eq!(
        stored.records.into_iter().collect::<Vec<_>>(),
        [
            (
                "pins".to_owned(),
                Touched {
                    reads: 1,
                    writes: 0
                }
            ),
            (
                "subscriptions".to_owned(),
                Touched {
                    reads: 4,
                    writes: 2
                }
            ),
        ]
    );
    let unheard = RecordStore::new(Memory::default());
    pollster::block_on(unheard.subscribe(&subscription)).unwrap();
    assert_eq!(heard.stored().map(|stored| stored.records.len()), Some(0));
}

#[test]
fn a_write_that_loses_a_race_to_an_unrelated_write_is_tried_again_and_then_given_up() {
    let entry = Entry::new(key());
    let twice = RecordStore::new(Memory::racing(2));
    assert_eq!(
        pollster::block_on(twice.put_entry(&entry, None)),
        Ok(Written::Written(Version(1)))
    );
    let thrice = RecordStore::new(Memory::racing(3));
    assert_eq!(
        pollster::block_on(thrice.put_entry(&entry, None)),
        Ok(Written::Conflict)
    );
    let pinning = RecordStore::new(Memory::racing(3));
    assert_eq!(
        pollster::block_on(pinning.put_pinned(&RouteId::new("r"), "1")),
        Err(StoreError::Unavailable {
            reason: "pins/r.json kept changing while herald wrote it".to_owned()
        })
    );
    let subscription = Subscription {
        destination: DestinationName::new("slack"),
        project: "p".to_owned(),
        subscriber: "u".to_owned(),
        inbox: None,
        pending: None,
    };
    let removing = RecordStore::new(Memory::default());
    pollster::block_on(removing.subscribe(&subscription)).unwrap();
    *removing_races(&removing) = 3;
    assert_eq!(
        pollster::block_on(removing.unsubscribe(&subscription)),
        Err(StoreError::Unavailable {
            reason: "subscriptions/slack/p/u.json kept changing while herald removed it".to_owned()
        })
    );
    *removing_races(&removing) = 2;
    assert_eq!(
        pollster::block_on(removing.unsubscribe(&subscription)),
        Ok(())
    );
    assert_eq!(
        pollster::block_on(removing.subscribers(&DestinationName::new("slack"), "p")),
        Ok(Vec::new())
    );
}

fn removing_races(store: &RecordStore<Memory>) -> std::sync::MutexGuard<'_, u32> {
    store.records().races.lock().unwrap()
}

#[test]
fn a_record_that_cannot_be_read_back_says_where_it_is() {
    let path = format!("ledger/{}.json", key());
    let garbled = RecordStore::new(Memory::holding(&path, b"not json"));
    let error = pollster::block_on(garbled.entry(&key())).unwrap_err();
    assert!(matches!(error, StoreError::Corrupt { .. }), "{error}");
    assert!(error.to_string().contains(&path), "{error}");
    let misshapen = RecordStore::new(Memory::holding(&path, br#"{"version":1,"record":7}"#));
    let error = pollster::block_on(misshapen.entry(&key())).unwrap_err();
    assert!(error.to_string().contains(&path), "{error}");
}

#[test]
fn a_corrupt_record_is_skipped_by_a_listing_and_reported_once() {
    let store = RecordStore::new(Memory::holding("deliveries/app.bad.json", b"not json"));
    let now: jiff::Timestamp = "2027-01-15T08:00:00Z".parse().unwrap();
    assert_eq!(
        pollster::block_on(store.admit(APP, "old", now)),
        Ok(herald_ports::Admitted::Fresh)
    );
    let later = now
        .checked_add(jiff::SignedDuration::from_hours(1))
        .unwrap();
    assert_eq!(pollster::block_on(store.expire_deliveries(later)), Ok(()));
    assert_eq!(
        pollster::block_on(store.admit(APP, "old", later)),
        Ok(herald_ports::Admitted::Fresh)
    );
    assert_eq!(store.skipped(), ["deliveries/app.bad.json"]);
    assert_eq!(store.skipped(), Vec::<String>::new());
    let latest = RecordStore::new(Memory::holding(
        "latest/gate.json",
        br#"{"version":1,"record":7}"#,
    ));
    assert_eq!(pollster::block_on(latest.every_latest()), Ok(Vec::new()));
    assert_eq!(latest.skipped(), ["latest/gate.json"]);
    let keys = RecordStore::new(Memory::holding("keys/bad.json", b"[]"));
    assert_eq!(
        pollster::block_on(herald_ports::Keyring::forget_before(&keys, later)),
        Ok(())
    );
    assert_eq!(keys.skipped(), ["keys/bad.json"]);
}

#[test]
fn a_record_listed_but_gone_by_the_time_it_is_read_is_left_out() {
    let vanished = Memory {
        listed: vec!["schedules/gone.json".to_owned()],
        ..Memory::default()
    };
    assert_eq!(
        pollster::block_on(RecordStore::new(vanished).every_schedule()),
        Ok(Vec::new())
    );
}
