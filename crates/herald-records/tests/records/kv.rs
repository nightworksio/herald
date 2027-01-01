//! The records a key-value store keeps, through the conformance suite every
//! store passes, and through a store that is down or changed underneath.

#![allow(
    clippy::unused_async_trait_impl,
    reason = "the fakes answer at once, and are written as the async trait they fake"
)]

use herald_ports::StoreError;
use herald_records::{KvRecords, RecordBackend, RecordStore, Wrote};
use herald_testing::{FakeKv, keyring_conformance, store_conformance};
use lunarlight_store::{Kv, Pair, Stamped, Versionstamp};

#[test]
fn a_directory_lists_what_it_holds_and_not_a_record_of_its_own_name() {
    let records = KvRecords::new(FakeKv::default(), "herald");
    pollster::block_on(async {
        records.write("notes", b"named", None).await.unwrap();
        records.write("notes/one", b"held", None).await.unwrap();
        assert_eq!(
            records.list("notes").await,
            Ok(vec!["notes/one".to_owned()])
        );
    });
}

#[test]
fn a_key_value_store_passes_the_conformance_suites() {
    assert_eq!(
        pollster::block_on(store_conformance(&RecordStore::new(KvRecords::new(
            FakeKv::default(),
            "herald"
        )))),
        Ok(())
    );
    assert_eq!(
        pollster::block_on(keyring_conformance(&RecordStore::new(KvRecords::new(
            FakeKv::default(),
            "/apps/herald/"
        )))),
        Ok(())
    );
}

#[test]
fn records_are_kept_under_the_prefix_and_listed_below_their_directory() {
    let records = KvRecords::new(FakeKv::default(), "apps/herald");
    for path in ["ledger/a", "ledger/b/c", "ledgers/d"] {
        assert_eq!(
            pollster::block_on(records.write(path, b"{}", None)),
            Ok(Wrote::Written)
        );
    }
    assert_eq!(
        pollster::block_on(records.list("ledger")),
        Ok(vec!["ledger/a".to_owned(), "ledger/b/c".to_owned()])
    );
    let read = pollster::block_on(records.read("ledger/a"))
        .unwrap()
        .unwrap();
    assert_eq!(read.bytes, b"{}");
    assert_eq!(
        pollster::block_on(records.write("ledger/a", b"[]", Some("stale"))),
        Ok(Wrote::Conflict)
    );
    assert_eq!(
        pollster::block_on(records.remove("ledger/a", "stale")),
        Ok(Wrote::Conflict)
    );
    assert_eq!(
        pollster::block_on(records.remove("ledger/a", &read.token)),
        Ok(Wrote::Written)
    );
    assert_eq!(
        pollster::block_on(records.remove("ledger/a", &read.token)),
        Ok(Wrote::Written)
    );
    assert_eq!(pollster::block_on(records.read("ledger/a")), Ok(None));
}

#[test]
fn each_key_value_and_versionstamp_a_store_is_sent_is_as_herald_has_always_written_it() {
    let kv = FakeKv::default();
    let records = KvRecords::new(&kv, "/apps/herald/");
    assert_eq!(
        pollster::block_on(records.write("ledger/a/b.json", b"{\"a\":1}", None)),
        Ok(Wrote::Written)
    );
    let key = ["apps", "herald", "ledger", "a", "b.json"].map(str::to_owned);
    assert_eq!(
        pollster::block_on(kv.list(&[])),
        Ok(vec![Pair {
            key: key.to_vec(),
            value: b"{\"a\":1}".to_vec(),
        }])
    );
    let stamped = pollster::block_on(kv.get(&key)).unwrap().unwrap();
    let read = pollster::block_on(records.read("ledger/a/b.json"))
        .unwrap()
        .unwrap();
    assert_eq!(read.token, stamped.versionstamp.0);
    assert_eq!(
        pollster::block_on(records.write("ledger/a/b.json", b"[]", Some(&read.token))),
        Ok(Wrote::Written)
    );
    assert_eq!(
        pollster::block_on(kv.get(&key))
            .unwrap()
            .map(|stamped| stamped.value),
        Some(b"[]".to_vec())
    );
}

#[derive(Debug)]
struct Down;

fn down() -> lunarlight_store::StoreError {
    lunarlight_store::StoreError::unavailable("down")
}

impl Kv for Down {
    async fn get(&self, _: &[String]) -> Result<Option<Stamped>, lunarlight_store::StoreError> {
        Err(down())
    }

    async fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, lunarlight_store::StoreError> {
        Err(down())
    }

    async fn delete_if(
        &self,
        _: &[String],
        _: Versionstamp,
    ) -> Result<bool, lunarlight_store::StoreError> {
        Ok(false)
    }

    async fn list(&self, _: &[String]) -> Result<Vec<Pair>, lunarlight_store::StoreError> {
        Err(down())
    }
}

#[derive(Debug)]
struct Refusing;

impl Kv for Refusing {
    async fn get(&self, _: &[String]) -> Result<Option<Stamped>, lunarlight_store::StoreError> {
        Ok(None)
    }

    async fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, lunarlight_store::StoreError> {
        Ok(None)
    }

    async fn delete_if(
        &self,
        _: &[String],
        _: Versionstamp,
    ) -> Result<bool, lunarlight_store::StoreError> {
        Err(down())
    }

    async fn list(&self, _: &[String]) -> Result<Vec<Pair>, lunarlight_store::StoreError> {
        Ok(vec![Pair {
            key: Vec::new(),
            value: Vec::new(),
        }])
    }
}

fn unavailable<T>() -> Result<T, StoreError> {
    Err(StoreError::Unavailable {
        reason: "down".to_owned(),
    })
}

#[test]
fn a_store_that_is_down_says_so_for_every_record() {
    let records = KvRecords::new(Down, "herald");
    assert_eq!(pollster::block_on(records.read("a")), unavailable());
    assert_eq!(pollster::block_on(records.list("a")), unavailable());
    assert_eq!(
        pollster::block_on(records.write("a", b"", None)),
        unavailable()
    );
    assert_eq!(pollster::block_on(records.remove("a", "1")), unavailable());
    let refusing = KvRecords::new(Refusing, "herald");
    assert_eq!(pollster::block_on(refusing.remove("a", "1")), unavailable());
    assert_eq!(pollster::block_on(refusing.list("a")), Ok(Vec::new()));
}

#[test]
fn an_earlier_path_the_store_refuses_holds_nothing_and_one_it_cannot_reach_is_unread() {
    struct Short;
    impl Kv for Short {
        async fn get(
            &self,
            key: &[String],
        ) -> Result<Option<Stamped>, lunarlight_store::StoreError> {
            match key[1].as_str() {
                "long" => Err(lunarlight_store::StoreError::refused("too long a key")),
                _ => Err(down()),
            }
        }

        async fn set_if(
            &self,
            _: &[String],
            _: Vec<u8>,
            _: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, lunarlight_store::StoreError> {
            Err(down())
        }

        async fn delete_if(
            &self,
            _: &[String],
            _: Versionstamp,
        ) -> Result<bool, lunarlight_store::StoreError> {
            Err(down())
        }

        async fn list(&self, key: &[String]) -> Result<Vec<Pair>, lunarlight_store::StoreError> {
            self.get(key).await.map(|_| Vec::new())
        }
    }
    let records = KvRecords::new(Short, "herald");
    assert!(pollster::block_on(records.read("long")).is_err());
    assert_eq!(pollster::block_on(records.read_earlier("long")), Ok(None));
    assert_eq!(
        pollster::block_on(records.read_earlier("down")),
        unavailable()
    );
}
