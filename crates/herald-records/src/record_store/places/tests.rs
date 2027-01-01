use std::sync::Mutex;

use herald_ports::Keeper as _;
use herald_testing::FakeKv;
use jiff::Timestamp;
use lunarlight_secret::Secret;

use super::*;
use crate::{KvRecords, Memory, Seal};

/// What the backend does with the removals it is sent, and what it answers
/// of the earlier paths.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Mood {
    /// What it is asked.
    #[default]
    Well,
    /// Fails every removal.
    Keeps,
    /// Fails every removal but those of earlier paths.
    KeepsNamed,
    /// Answers that nothing is at an earlier path.
    Hides,
}

/// Records in `R` that note what they are asked.
#[derive(Default)]
struct Watched<R> {
    records: R,
    mood: Mutex<Mood>,
    asked: Mutex<Vec<String>>,
}

impl<R> Watched<R> {
    fn note(&self, what: &str, path: &str) {
        self.asked.lock().unwrap().push(format!("{what} {path}"));
    }

    fn feels(&self, mood: Mood) {
        *self.mood.lock().unwrap() = mood;
    }

    fn mood(&self) -> Mood {
        *self.mood.lock().unwrap()
    }

    fn taken(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

impl<R: RecordBackend> RecordBackend for Watched<R> {
    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        self.note("read", path);
        self.records.read(path).await
    }

    async fn read_earlier(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        self.note("earlier", path);
        if self.mood() == Mood::Hides {
            return Ok(None);
        }
        self.records.read(path).await
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        self.note("list", directory);
        self.records.list(directory).await
    }

    async fn list_earlier(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        self.note("list earlier", directory);
        self.records.list(directory).await
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        self.note("write", path);
        self.records.write(path, bytes, replacing).await
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        self.note("remove", path);
        match self.mood() {
            Mood::Keeps => Err(StoreError::corrupt("kept")),
            Mood::KeepsNamed if path.contains("~~") => Err(StoreError::corrupt("kept")),
            _ => self.records.remove(path, replacing).await,
        }
    }
}

fn store() -> RecordStore<Watched<Memory>> {
    RecordStore::new(Watched::default())
}

fn place() -> Place {
    Place::directory("latest").holding(&"p".repeat(400))
}

fn block<T>(future: impl Future<Output = T>) -> T {
    pollster::block_on(future)
}

/// What `store` reads at `place`, with its version.
fn read<R: RecordBackend>(store: &RecordStore<R>, place: &Place) -> Option<(String, u64)> {
    block(store.record::<String>(place))
        .unwrap()
        .map(|held| (held.value, held.version.0))
}

fn held(value: &str, version: u64) -> (String, u64) {
    (value.to_owned(), version)
}

fn put<R: RecordBackend>(
    store: &RecordStore<R>,
    place: &Place,
    value: &str,
    expected: Option<u64>,
) -> Written {
    block(store.compare_and_set(place, &value, expected.map(Version))).unwrap()
}

fn written(version: u64) -> Written {
    Written::Written(Version(version))
}

/// Whether anything is at each path of `place`: the earlier one, then the
/// one it is written at.
fn there<R: RecordBackend>(store: &RecordStore<Watched<R>>, place: &Place) -> Vec<bool> {
    place
        .paths()
        .map(|path| block(store.records().records.read(path)).unwrap().is_some())
        .collect()
}

#[test]
fn a_record_whose_name_is_written_out_is_asked_for_at_one_path_alone() {
    let store = store();
    let short = Place::record("latest/p.json");
    assert_eq!(put(&store, &short, "one", None), written(1));
    assert_eq!(
        store.records().taken(),
        ["read latest/p.json", "write latest/p.json"]
    );
    assert_eq!(put(&store, &short, "two", Some(1)), written(2));
    block(store.kept(&short, &"three")).unwrap();
    block(store.added(&short, &"four")).unwrap();
    assert_eq!(read(&store, &short), Some(held("three", 2)));
    assert_eq!(
        block(store.records().records.read(short.path()))
            .unwrap()
            .unwrap()
            .bytes,
        br#"{"record":"three","version":2}"#
    );
    store.records().taken();
    assert_eq!(
        block(store.all::<String>(&Place::directory("latest"))),
        Ok(vec!["three".to_owned()])
    );
    block(store.removed(&short)).unwrap();
    assert_eq!(
        store.records().taken(),
        [
            "list latest",
            "read latest/p.json",
            "read latest/p.json",
            "remove latest/p.json"
        ]
    );
}

#[test]
fn a_shortened_record_is_asked_for_at_its_earlier_path_first() {
    let store = store();
    let place = place();
    let (earlier, path) = (place.earlier().unwrap(), place.path());
    put(&store, &place.written_out(), "one", None);
    store.records().taken();
    assert_eq!(read(&store, &place), Some(held("one", 1)));
    assert_eq!(
        store.records().taken(),
        [format!("earlier {earlier}"), format!("read {path}")]
    );
    assert_eq!(put(&store, &place, "two", Some(1)), written(2));
    assert_eq!(
        store.records().taken(),
        [
            format!("earlier {earlier}"),
            format!("read {path}"),
            format!("write {path}"),
            format!("remove {earlier}")
        ]
    );
    assert_eq!(there(&store, &place), [false, true]);
    assert_eq!(put(&store, &place, "three", Some(2)), written(3));
    assert_eq!(
        store.records().taken(),
        [
            format!("earlier {earlier}"),
            format!("read {path}"),
            format!("write {path}")
        ]
    );
    store.records().taken();
    block(store.removed(&place)).unwrap();
    assert_eq!(
        store.records().taken(),
        [
            format!("earlier {earlier}"),
            format!("read {path}"),
            format!("remove {path}")
        ]
    );
    assert_eq!(there(&store, &place), [false, false]);
    block(store.added(&place, &"four")).unwrap();
    assert_eq!(
        store.records().taken(),
        [
            format!("earlier {earlier}"),
            format!("read {path}"),
            format!("write {path}")
        ]
    );
}

#[test]
fn a_write_compares_the_version_a_read_gives_wherever_the_record_is() {
    let store = store();
    let place = place();
    let old = place.written_out();
    put(&store, &old, "one", None);
    put(&store, &old, "two", Some(1));
    for stale in [None, Some(1), Some(3)] {
        assert_eq!(put(&store, &place, "lost", stale), Written::Conflict);
    }
    assert_eq!(there(&store, &place), [true, false]);
    assert_eq!(put(&store, &place, "three", Some(2)), written(3));
    for stale in [None, Some(2)] {
        assert_eq!(put(&store, &place, "lost", stale), Written::Conflict);
    }
    assert_eq!(read(&store, &place), Some(held("three", 3)));
}

#[test]
fn what_an_earlier_herald_writes_beside_a_shortened_record_is_seen() {
    let store = store();
    let place = place();
    let old = place.written_out();
    put(&store, &place, "one", None);
    put(&store, &place, "two", Some(1));
    assert_eq!(put(&store, &old, "theirs", None), written(1));
    assert_eq!(read(&store, &place), Some(held("theirs", 3)));
    assert_eq!(put(&store, &place, "lost", Some(2)), Written::Conflict);
    block(store.kept(&place, &"ours")).unwrap();
    assert_eq!(read(&store, &place), Some(held("ours", 3)));
    assert_eq!(there(&store, &place), [false, true]);
    block(store.kept(&old, &"theirs again")).unwrap();
    assert_eq!(read(&store, &place), Some(held("theirs again", 4)));
}

#[test]
fn a_record_left_at_its_earlier_path_is_not_read_for_the_one_that_replaced_it() {
    let store = store();
    let place = place();
    let old = place.written_out();
    put(&store, &old, "one", None);
    store.records().feels(Mood::Keeps);
    block(store.kept(&place, &"two")).unwrap();
    assert_eq!(there(&store, &place), [true, true]);
    assert_eq!(read(&store, &place), Some(held("two", 1)));
    assert_eq!(put(&store, &place, "three", Some(1)), written(2));
    assert_eq!(read(&store, &place), Some(held("three", 2)));
    store.records().feels(Mood::Hides);
    assert_eq!(put(&store, &place, "four", Some(2)), written(3));
    store.records().feels(Mood::Well);
    assert_eq!(there(&store, &place), [true, true]);
    assert_eq!(read(&store, &place), Some(held("four", 3)));
    assert_eq!(put(&store, &old, "theirs", Some(1)), written(2));
    assert_eq!(read(&store, &place), Some(held("theirs", 5)));
    assert_eq!(put(&store, &place, "five", Some(5)), written(6));
    assert_eq!(there(&store, &place), [false, true]);
}

#[test]
fn a_record_held_at_both_of_its_paths_is_listed_once_and_removed_from_both() {
    let store = store();
    let directory = Place::directory("latest");
    let place = place();
    put(&store, &Place::record("latest/a.json"), "a", None);
    put(&store, &Place::record("latest/z.json"), "z", None);
    put(&store, &place.written_out(), "one", None);
    store.records().feels(Mood::Keeps);
    put(&store, &place, "two", Some(1));
    assert_eq!(block(store.records().list("latest")).unwrap().len(), 4);
    assert_eq!(
        block(store.all::<String>(&directory)),
        Ok(["a", "two", "z"].map(ToOwned::to_owned).to_vec())
    );
    store.records().feels(Mood::Well);
    for listed in block(store.places(&directory)).unwrap() {
        block(store.removed(&listed)).unwrap();
    }
    assert_eq!(block(store.records().list("latest")), Ok(Vec::new()));
}

#[test]
fn a_shortened_directory_is_listed_at_both_of_its_paths() {
    let store = store();
    let directory = Place::directory(format!("outbox/{}", "a".repeat(400)));
    let [one, two, three] = ["1", "2", "3"].map(|name| directory.holding(name));
    for place in [&one, &two] {
        put(&store, &place.written_out(), "old", None);
    }
    store.records().feels(Mood::Keeps);
    put(&store, &two, "moved", Some(1));
    put(&store, &three, "new", None);
    store.records().taken();
    assert_eq!(block(store.places(&directory)).unwrap().len(), 3);
    assert_eq!(
        store.records().taken(),
        [
            format!("list earlier {}", directory.earlier().unwrap()),
            format!("list {}", directory.path())
        ]
    );
    assert_eq!(
        block(store.all::<String>(&directory)),
        Ok(["old", "moved", "new"].map(ToOwned::to_owned).to_vec())
    );
}

#[test]
fn a_removal_that_stops_between_the_paths_leaves_the_record_and_not_the_one_it_replaced() {
    let store = store();
    let place = place();
    put(&store, &place.written_out(), "one", None);
    store.records().feels(Mood::Keeps);
    put(&store, &place, "two", Some(1));
    store.records().feels(Mood::KeepsNamed);
    assert_eq!(
        block(store.removed(&place)),
        Err(StoreError::corrupt("kept"))
    );
    assert_eq!(there(&store, &place), [false, true]);
    assert_eq!(read(&store, &place), Some(held("two", 2)));
}

#[test]
fn nothing_is_added_where_a_record_is_at_either_path() {
    let store = store();
    let place = place();
    block(store.added(&place.written_out(), &"one")).unwrap();
    block(store.added(&place, &"two")).unwrap();
    assert_eq!(read(&store, &place), Some(held("one", 1)));
    assert_eq!(there(&store, &place), [true, false]);
    block(store.removed(&place)).unwrap();
    block(store.added(&place, &"three")).unwrap();
    block(store.added(&place, &"four")).unwrap();
    assert_eq!(read(&store, &place), Some(held("three", 1)));
    assert_eq!(there(&store, &place), [false, true]);
}

/// Whether a record sealed at its earlier path in `records` is opened there
/// and sealed anew at the path it is written at.
fn sealed_anew<R: RecordBackend>(records: R) {
    let seal = Seal::new(Secret::named("HERALD_STORE_KEY", "k"));
    let store = RecordStore::new(records).sealed(seal.clone());
    let place = place();
    put(&store, &place.written_out(), "one", None);
    assert_eq!(read(&store, &place), Some(held("one", 1)));
    assert_eq!(put(&store, &place, "two", Some(1)), written(2));
    assert_eq!(read(&store, &place), Some(held("two", 2)));
    let blob = block(store.records().read(place.path())).unwrap().unwrap();
    assert!(seal.opened(place.path(), &blob.bytes).is_ok());
    assert!(seal.opened(place.earlier().unwrap(), &blob.bytes).is_err());
    assert_eq!(
        block(store.records().read(place.earlier().unwrap())),
        Ok(None)
    );
}

#[test]
fn a_record_is_opened_under_its_earlier_path_and_sealed_under_the_one_it_is_written_at() {
    sealed_anew(Memory::default());
    sealed_anew(KvRecords::new(FakeKv::default(), "herald"));
}

#[test]
fn a_record_that_cannot_be_read_is_reported_at_the_path_it_is_at() {
    let place = place();
    for path in place.paths() {
        for (bytes, number) in [
            (&b"no record"[..], false),
            (br#"{"version":1,"record":7}"#, true),
        ] {
            let store = store();
            block(store.records().write(path, bytes, None)).unwrap();
            assert_eq!(block(store.listed::<Timestamp>(&place)).unwrap(), None);
            assert_eq!(store.skipped(), [path]);
            assert_eq!(block(store.record::<u8>(&place)).is_ok(), number);
        }
    }
}
