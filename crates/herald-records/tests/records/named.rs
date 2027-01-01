//! Records whose names are too long to be written out, as an earlier herald
//! kept them and as one beside this one writes them, over each backend.

#![allow(
    clippy::unused_async_trait_impl,
    reason = "the fake answers at once, and is written as the async trait it fakes"
)]

use herald_core::{Chore, DestinationName, Identity, Key, Latest, RouteId, Schedule, Subscription};
use herald_ports::{
    Admitted, Announcements as _, Deliveries as _, Keyring as _, Notes as _, Published as _,
    RecordOptions, Schedules as _, Subscriptions as _, Version, Versioned, Written,
};
use herald_records::{KvRecords, LAYOUT, Memory, RecordBackend, RecordStore, SqlRecords, Wrote};
use herald_testing::{FakeKv, ScriptedSql};
use jiff::Timestamp;
use lunarlight_store::{Answer, Kv, Pair, Stamped, StoreError, Value, Versionstamp};
use serde_json::json;

use crate::branch::{FORGES, block, model, opened};

/// A name too long to be written out, told from another by `last`.
fn long(last: &str) -> String {
    format!("{}{last}", "n".repeat(400))
}

/// `name` as it is named in a path once it is too long.
fn digested(name: &str) -> String {
    format!("~~{}", herald_core::digest(name))
}

/// What an earlier herald writes: `record` at `version`, at `path` with its
/// names written out, whatever is there.
fn old(records: &impl RecordBackend, path: &str, version: u64, record: &serde_json::Value) {
    block(async {
        let there = records.read(path).await.unwrap();
        let bytes = json!({"version": version, "record": record}).to_string();
        let token = there.as_ref().map(|there| there.token.as_str());
        assert_eq!(
            records.write(path, bytes.as_bytes(), token).await,
            Ok(Wrote::Written)
        );
    });
}

/// Whether anything is at `path`.
fn there(records: &impl RecordBackend, path: &str) -> bool {
    block(records.read(path)).unwrap().is_some()
}

fn latest(project: &str, title: &str) -> serde_json::Value {
    json!({
        "project": project,
        "newest": {
            "kind": "release",
            "title": title,
            "body": "",
            "links": {},
            "attributes": {},
            "occurred": "2026-11-01T12:00:00Z"
        },
        "stable": null,
        "routes": []
    })
}

fn announced(project: &str, title: &str) -> Latest {
    serde_json::from_value(latest(project, title)).unwrap()
}

/// What a project last announced, found, compared, replaced and removed
/// where an earlier herald kept it in `records`, and read from there again
/// where one writes it beside `store`.
fn announcements<R: RecordBackend>(records: &impl RecordBackend, store: &RecordStore<R>) {
    let project = long("p");
    let path = format!("latest/{project}.json");
    let shortened = format!("latest/{}.json", digested(&project));
    let kept = |title: &str, version| {
        Ok(Some(Versioned {
            value: announced(&project, title),
            version: Version(version),
        }))
    };
    let put = |title: &str, expected: Option<u64>| {
        block(store.put_latest(&announced(&project, title), expected.map(Version))).unwrap()
    };
    old(records, &path, 3, &latest(&project, "theirs"));
    assert_eq!(block(store.latest(&project)), kept("theirs", 3));
    assert_eq!(put("lost", None), Written::Conflict);
    assert_eq!(put("lost", Some(2)), Written::Conflict);
    assert_eq!(put("ours", Some(3)), Written::Written(Version(4)));
    assert_eq!(block(store.latest(&project)), kept("ours", 4));
    assert!(!there(records, &path) && there(records, &shortened));

    old(records, &path, 1, &latest(&project, "theirs again"));
    assert_eq!(block(store.latest(&project)), kept("theirs again", 5));
    assert_eq!(
        block(store.every_latest()),
        Ok(vec![announced(&project, "theirs again")])
    );
    assert_eq!(put("lost", Some(4)), Written::Conflict);
    assert_eq!(put("ours again", Some(5)), Written::Written(Version(6)));
    assert_eq!(
        block(store.every_latest()),
        Ok(vec![announced(&project, "ours again")])
    );

    old(records, &path, 1, &latest(&project, "theirs"));
    block(store.forget_latest(&project)).unwrap();
    assert!(!there(records, &path) && !there(records, &shortened));
}

/// A subscriber kept under three long names, in a directory of two.
fn subscribers<R: RecordBackend>(records: &impl RecordBackend, store: &RecordStore<R>) {
    let destination = DestinationName::new(long("d"));
    let (project, subscriber) = (long("p"), long("s"));
    let path = format!("subscriptions/{}/{project}/{subscriber}.json", long("d"));
    let following = |subscriber: &str, inbox: Option<&str>| Subscription {
        destination: destination.clone(),
        project: project.clone(),
        subscriber: subscriber.to_owned(),
        inbox: inbox.map(ToOwned::to_owned),
        pending: None,
    };
    let held = || block(store.subscribers(&destination, &project)).unwrap();
    let theirs = following(&subscriber, Some("theirs"));
    let ours = following(&subscriber, Some("ours"));
    old(records, &path, 1, &json!(theirs));
    assert_eq!(held(), std::slice::from_ref(&theirs));
    block(store.subscribe(&ours)).unwrap();
    assert_eq!(held(), std::slice::from_ref(&ours));
    assert!(!there(records, &path));
    old(records, &path, 1, &json!(theirs));
    assert_eq!(held(), [theirs]);
    let short = following("u", None);
    block(store.subscribe(&short)).unwrap();
    assert_eq!(held().len(), 2);
    block(store.unsubscribe(&ours)).unwrap();
    assert_eq!(held(), [short]);
}

/// Deliveries, keys, audits and schedules of long names, found, listed once
/// and forgotten where an earlier herald kept them.
fn listed<R: RecordBackend>(records: &impl RecordBackend, store: &RecordStore<R>) {
    let (then, later) = (
        Timestamp::UNIX_EPOCH,
        "2026-11-01T12:00:00Z".parse().unwrap(),
    );
    let name = long("i");
    let delivery = format!("deliveries/github.{name}.json");
    old(records, &delivery, 1, &json!(then));
    assert_eq!(block(store.seen("github", &name)), Ok(true));
    assert_eq!(
        block(store.admit("github", &name, later)),
        Ok(Admitted::Seen)
    );
    block(store.expire_deliveries(later)).unwrap();
    assert!(!there(records, &delivery));
    assert_eq!(
        block(store.admit("github", &name, later)),
        Ok(Admitted::Fresh)
    );

    let known = format!("keys/{name}.json");
    let key = json!({"owner": "ana", "pem": "theirs", "fetched": then});
    old(records, &known, 1, &key);
    assert!(block(store.known(&name)).unwrap().is_some());
    block(store.forget_before(later)).unwrap();
    assert!(!there(records, &known));

    let audit = format!("audits/{name}.2026-11-01.json");
    let day = json!({"peer": name, "day": "2026-11-01", "entries": []});
    old(records, &audit, 1, &day);
    let days = block(store.audits(&name)).unwrap();
    assert_eq!(days.len(), 1);
    block(store.put_audit(&days[0], Some(Version(1)))).unwrap();
    assert_eq!(block(store.audits(&name)), Ok(days));
    assert_eq!(block(store.audits(&long("other"))), Ok(Vec::new()));
    block(store.expire_audits("2026-11-01")).unwrap();
    assert_eq!(block(store.audits(&name)).unwrap().len(), 1);
    block(store.expire_audits("2026-11-02")).unwrap();
    assert_eq!(block(store.audits(&name)), Ok(Vec::new()));

    let schedule = Schedule {
        key: Key::derive(&RouteId::new("r"), &Identity::new("i")),
        route: RouteId::new("r"),
        thread: name.clone(),
        chore: Chore::Lock,
        due: later,
    };
    let path = format!("schedules/{}.{name}.Lock.json", schedule.key);
    old(records, &path, 1, &json!(schedule));
    let schedules = std::slice::from_ref(&schedule);
    block(store.put_schedules(schedules, &[])).unwrap();
    assert_eq!(block(store.every_schedule()).unwrap(), schedules);
    block(store.put_schedules(&[], schedules)).unwrap();
    assert_eq!(block(store.every_schedule()), Ok(Vec::new()));
}

/// The outbox of an actor of a long name, paged over what an earlier herald
/// and this one listed in it.
fn outboxes<R: RecordBackend>(records: &impl RecordBackend, store: &RecordStore<R>) {
    let actor = long("a");
    let at = |day: u32| -> Timestamp { format!("2026-11-0{day}T12:00:00Z").parse().unwrap() };
    let key = |id: &str| Key::derive(&RouteId::new("r"), &Identity::new(id));
    let (one, two) = (key("1"), key("2"));
    old(
        records,
        &format!("notes/{one}.json"),
        1,
        &json!({"actor": actor, "key": one, "note": "one", "at": at(1)}),
    );
    let path = format!(
        "outbox/{actor}/{}.json",
        herald_ports::Outboxed::name(at(1), &one)
    );
    old(records, &path, 1, &json!(one.to_string()));
    block(store.put_note(&actor, &two, "two", at(2))).unwrap();
    let page = |after: Option<&str>, most| block(store.outbox(&actor, after, most)).unwrap();
    let first = page(None, 1);
    assert_eq!((first.total, first.notes), (2, vec!["two".to_owned()]));
    let next = page(first.next.as_deref(), 1);
    assert_eq!(next.notes, ["one"]);
    block(store.put_note(&actor, &one, "one", at(1))).unwrap();
    assert!(!there(records, &path));
    assert_eq!(page(None, 9).total, 2);
    block(store.expire_notes(at(3))).unwrap();
    assert_eq!(page(None, 9).total, 0);
}

fn every<R: RecordBackend>(records: &impl RecordBackend, store: &RecordStore<R>) {
    announcements(records, store);
    subscribers(records, store);
    listed(records, store);
    outboxes(records, store);
}

#[test]
fn records_of_long_names_move_to_shorter_ones_in_memory() {
    let store = RecordStore::new(Memory::default());
    every(store.records(), &store);
}

/// A key-value store that refuses to write a key of more than 512 bytes.
struct Bounded<'a>(&'a FakeKv);

impl Kv for Bounded<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let bytes: usize = key.iter().map(|part| part.len() + 1).sum();
        assert!(bytes <= 512, "{bytes} bytes: {key:?}");
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

#[test]
fn records_of_long_names_move_to_keys_a_key_value_store_takes() {
    let kv = FakeKv::default();
    let store = RecordStore::new(KvRecords::new(Bounded(&kv), "herald"));
    every(&KvRecords::new(&kv, "herald"), &store);
}

#[test]
fn records_of_long_names_move_to_shorter_ones_on_a_branch_of_each_forge() {
    for forge in FORGES {
        let model = model(forge);
        let store = opened(forge, &model, RecordOptions::default()).unwrap();
        every(store.records(), &store);
        assert_eq!(model.strays(), Vec::<String>::new(), "{forge}");
    }
}

#[test]
fn a_record_of_a_long_name_moves_to_a_shorter_one_in_a_database() {
    let project = long("p");
    let body = json!({"version": 3, "record": latest(&project, "theirs")}).to_string();
    let text = |text: &str| Value::Text(text.to_owned());
    let changed = Answer::changed(1);
    let sql = [
        vec![
            Answer::default(),
            Answer::default(),
            Answer::default(),
            Answer::rows(vec![vec![Value::Integer(LAYOUT)]]),
        ],
        vec![Answer::rows(vec![vec![
            text(&body),
            text("0f3a"),
            Value::Integer(7),
        ]])],
        vec![Answer::default()],
        vec![changed.clone()],
        vec![changed, Answer::default()],
    ]
    .into_iter()
    .fold(ScriptedSql::default(), |sql, answers| {
        sql.answering(Ok(answers))
    });
    let store = RecordStore::new(block(SqlRecords::open(&sql)).unwrap());
    assert_eq!(
        block(store.put_latest(&announced(&project, "ours"), Some(Version(3)))),
        Ok(Written::Written(Version(4)))
    );
    let sent = sql.sent();
    let of: Vec<(&str, &Value)> = sent[1..]
        .iter()
        .map(|statements| {
            let verb = statements[0].sql.split(' ').next().unwrap();
            (verb, &statements[0].params[0])
        })
        .collect();
    let path = text(&format!("latest/{project}.json"));
    let shortened = text(&format!("latest/{}.json", digested(&project)));
    assert_eq!(
        of,
        [
            ("SELECT", &path),
            ("SELECT", &shortened),
            ("INSERT", &shortened),
            ("DELETE", &path)
        ]
    );
}

#[test]
fn a_name_longer_than_a_branch_reads_is_kept_under_its_digest() {
    for forge in FORGES {
        let model = model(forge);
        let store = opened(forge, &model, RecordOptions::default()).unwrap();
        let project = "p".repeat(5000);
        let path = format!("latest/{project}.json");
        assert!(block(store.records().read(&path)).is_err(), "{forge}");
        let kept = announced(&project, "ours");
        assert_eq!(
            block(store.put_latest(&kept, None)),
            Ok(Written::Written(Version(1))),
            "{forge}"
        );
        assert_eq!(block(store.every_latest()), Ok(vec![kept]), "{forge}");
        block(store.forget_latest(&project)).unwrap();
        assert_eq!(block(store.latest(&project)), Ok(None), "{forge}");
        let subscription = Subscription {
            destination: DestinationName::new("slack"),
            project: project.clone(),
            subscriber: "u".to_owned(),
            inbox: None,
            pending: None,
        };
        let directory = format!("subscriptions/slack/{project}");
        assert!(block(store.records().list(&directory)).is_err(), "{forge}");
        block(store.subscribe(&subscription)).unwrap();
        assert_eq!(
            block(store.subscribers(&subscription.destination, &project)),
            Ok(vec![subscription]),
            "{forge}"
        );
    }
}
