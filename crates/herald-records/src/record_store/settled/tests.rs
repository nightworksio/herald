use std::sync::Mutex;

use herald_core::{Cursor, Identity, SourceName};
use herald_ports::{Cursors as _, Version, Written};

use super::*;
use crate::Memory;
use crate::records::Blob;

/// What the next write or removal does: lands and answers as unreachable,
/// or is lost and answers as unreachable, or is lost to a write of another
/// run first, or is refused as lost with no other write there, as by an
/// unfinished part of the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    Landed,
    Lost,
    Raced,
    Refused,
}

/// Memory whose next writes and removals fail as `next` says, in turn.
struct Flaky {
    memory: Memory,
    next: Mutex<Vec<Next>>,
    writes: Mutex<usize>,
}

impl Flaky {
    fn failing(next: &[Next]) -> Self {
        Self {
            memory: Memory::default(),
            next: Mutex::new(next.to_vec()),
            writes: Mutex::new(0),
        }
    }

    fn next(&self) -> Option<Next> {
        let mut next = self.next.lock().unwrap();
        (!next.is_empty()).then(|| next.remove(0))
    }

    fn writes(&self) -> usize {
        *self.writes.lock().unwrap()
    }
}

fn unreachable() -> StoreError {
    StoreError::Unavailable {
        reason: "GitHub answered 502".to_owned(),
    }
}

impl RecordBackend for Flaky {
    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        self.memory.read(path).await
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        self.memory.list(directory).await
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        *self.writes.lock().unwrap() += 1;
        match self.next() {
            None => self.memory.write(path, bytes, replacing).await,
            Some(Next::Landed) => {
                self.memory.write(path, bytes, replacing).await?;
                Err(unreachable())
            }
            Some(Next::Lost) => Err(unreachable()),
            Some(Next::Raced) => {
                self.memory.write(path, ANOTHER_RUNS, replacing).await?;
                Err(unreachable())
            }
            Some(Next::Refused) => Ok(Wrote::Conflict),
        }
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        match self.next() {
            None => self.memory.remove(path, replacing).await,
            Some(Next::Landed) => {
                self.memory.remove(path, replacing).await?;
                Err(unreachable())
            }
            Some(Next::Lost) => Err(unreachable()),
            Some(Next::Raced) => {
                self.memory
                    .write(path, ANOTHER_RUNS, Some(replacing))
                    .await?;
                Err(unreachable())
            }
            Some(Next::Refused) => Ok(Wrote::Conflict),
        }
    }
}

fn source() -> SourceName {
    SourceName::new("gate")
}

fn cursor(seen: &str) -> Cursor {
    Cursor {
        seen: vec![Identity::new(seen)],
        ..Cursor::default()
    }
}

/// A record another run wrote first.
const ANOTHER_RUNS: &[u8] = br#"{"version":1,"record":{"seen":["v0"]}}"#;

#[test]
fn a_write_that_landed_unanswered_is_taken_as_written_and_not_made_again() {
    let store = RecordStore::new(Flaky::failing(&[Next::Landed]));
    let written = pollster::block_on(store.put_cursor(&source(), &cursor("v1"), None));
    assert_eq!(written, Ok(Written::Written(Version(1))));
    assert_eq!(store.records().writes(), 1);
    let kept = pollster::block_on(store.cursor(&source()))
        .unwrap()
        .unwrap();
    assert_eq!(kept.value, cursor("v1"));
}

#[test]
fn a_write_that_was_lost_is_made_again_while_its_record_is_unchanged() {
    let store = RecordStore::new(Flaky::failing(&[Next::Lost, Next::Lost]));
    let written = pollster::block_on(store.put_cursor(&source(), &cursor("v1"), None));
    assert_eq!(written, Ok(Written::Written(Version(1))));
    assert_eq!(store.records().writes(), 3);
}

#[test]
fn a_write_another_run_beat_is_lost_to_it() {
    let store = RecordStore::new(Flaky::failing(&[Next::Raced]));
    let written = pollster::block_on(store.put_cursor(&source(), &cursor("v1"), None));
    assert_eq!(written, Ok(Written::Conflict));
    assert_eq!(store.records().writes(), 1);
}

#[test]
fn a_write_that_stays_unreachable_fails_once_its_attempts_are_spent() {
    let store = RecordStore::new(Flaky::failing(&[Next::Lost; 3]));
    let written = pollster::block_on(store.put_cursor(&source(), &cursor("v1"), None));
    assert_eq!(written, Err(unreachable()));
    assert_eq!(store.records().writes(), 3);
}

#[test]
fn a_removal_that_landed_or_was_lost_is_settled_by_reading_back() {
    for (next, removed) in [
        (vec![Next::Landed], true),
        (vec![Next::Lost], true),
        (vec![Next::Lost; 3], false),
    ] {
        let store = RecordStore::new(Flaky::failing(&[]));
        pollster::block_on(async {
            store
                .put_cursor(&source(), &cursor("v1"), None)
                .await
                .unwrap();
            *store.records().next.lock().unwrap() = next.clone();
            let place = crate::paths::cursor(&source());
            let gone = store.removed(&place).await;
            assert_eq!(gone.is_ok(), removed, "{next:?}");
            assert_eq!(
                store.records().read(place.path()).await.unwrap().is_none(),
                removed
            );
        });
    }
}

#[test]
fn a_removal_another_run_beat_is_lost_to_it() {
    let store = RecordStore::new(Flaky::failing(&[]));
    pollster::block_on(async {
        store
            .put_cursor(&source(), &cursor("v1"), None)
            .await
            .unwrap();
        let path = crate::paths::cursor(&source()).path().to_owned();
        let token = store.records().read(&path).await.unwrap().unwrap().token;
        *store.records().next.lock().unwrap() = vec![Next::Raced];
        assert_eq!(
            store.settled_removal(&path, &token).await,
            Ok(Wrote::Conflict)
        );
    });
}

#[test]
fn a_write_or_removal_sent_again_and_refused_as_lost_fails_as_the_one_before_it() {
    let store = RecordStore::new(Flaky::failing(&[Next::Lost, Next::Refused]));
    let written = pollster::block_on(store.put_cursor(&source(), &cursor("v1"), None));
    assert_eq!(written, Err(unreachable()));
    assert_eq!(store.records().writes(), 2);
    let store = RecordStore::new(Flaky::failing(&[]));
    pollster::block_on(async {
        store
            .put_cursor(&source(), &cursor("v1"), None)
            .await
            .unwrap();
        let path = crate::paths::cursor(&source()).path().to_owned();
        let token = store.records().read(&path).await.unwrap().unwrap().token;
        *store.records().next.lock().unwrap() = vec![Next::Lost, Next::Refused];
        assert_eq!(
            store.settled_removal(&path, &token).await,
            Err(unreachable())
        );
    });
}

#[test]
fn a_replacing_write_that_was_lost_is_made_again_only_while_the_record_it_replaces_is_there() {
    let store = RecordStore::new(Flaky::failing(&[]));
    pollster::block_on(async {
        store
            .put_cursor(&source(), &cursor("v1"), None)
            .await
            .unwrap();
        let path = crate::paths::cursor(&source()).path().to_owned();
        let token = store.records().read(&path).await.unwrap().unwrap().token;
        *store.records().next.lock().unwrap() = vec![Next::Lost];
        assert_eq!(
            store.settled_write(&path, ANOTHER_RUNS, Some(&token)).await,
            Ok(Wrote::Written)
        );
        let held = store.records().read(&path).await.unwrap().unwrap();
        assert_eq!(held.bytes, ANOTHER_RUNS);
        store
            .records()
            .memory
            .remove(&path, &held.token)
            .await
            .unwrap();
        *store.records().next.lock().unwrap() = vec![Next::Lost];
        assert_eq!(
            store.settled_write(&path, b"{}", Some(&held.token)).await,
            Ok(Wrote::Conflict)
        );
    });
}
