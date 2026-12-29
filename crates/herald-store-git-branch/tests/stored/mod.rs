//! What every store on a branch does, its kind opened over a model of its
//! forge.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::future::ready;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use herald_core::RouteId;
use herald_kinds::{
    GITHUB_REPOSITORY, GITHUB_TOKEN, KvAt, Local, Opened, Opening, SqlAt, StoreConfig as _,
    StoreKind,
};
use herald_ports::{DynStore, Erased, Pins as _, RecordOptions};
use herald_testing::{FakeClock, FakeSecrets, FakeSigner, store_conformance};
use lunarlight_clock::Clock;
use lunarlight_http::DynHttp;
use lunarlight_rand::Random;
use lunarlight_secret::DynSecrets;
use lunarlight_store::{DynKv, DynSql};
use serde_json::Value;

#[path = "../../../herald-records/tests/forge/mod.rs"]
pub mod forge;

use forge::{Holds, Model};

/// The secret every store here is given its token in.
pub const TOKEN: &str = "STORE_TOKEN";

/// A host that reaches `model` alone.
struct Host {
    model: Model,
    vars: BTreeMap<&'static str, &'static str>,
    secrets: FakeSecrets,
    nonces: AtomicU64,
}

impl Host {
    fn new(model: &Model) -> Self {
        Self {
            model: model.clone(),
            vars: BTreeMap::from([(GITHUB_REPOSITORY, "o/r")]),
            secrets: FakeSecrets::default()
                .with(TOKEN, "hunter2")
                .with(GITHUB_TOKEN, "hunter2"),
            nonces: AtomicU64::new(0),
        }
    }
}

impl Opening for Host {
    fn connect(&self, _: &str) -> Result<Box<dyn DynHttp + Send>, String> {
        Ok(Box::new(self.model.clone()))
    }

    fn var(&self, name: &str) -> Option<Cow<'_, str>> {
        self.vars.get(name).map(|value| Cow::Borrowed(*value))
    }

    fn secrets(&self) -> &dyn DynSecrets {
        &self.secrets
    }

    fn clock(&self) -> Box<dyn Clock + Send> {
        Box::new(FakeClock::at(jiff::Timestamp::UNIX_EPOCH))
    }

    fn nonce(&self) -> String {
        self.nonces.fetch_add(1, Ordering::Relaxed).to_string()
    }

    fn random(&self) -> Box<dyn Random + Send> {
        Box::new(FakeSigner)
    }

    fn sql<'a>(&'a self, _: SqlAt<'a>) -> Local<'a, Result<Box<dyn DynSql + Send>, String>> {
        Box::pin(ready(Err("no database".to_owned())))
    }

    fn kv<'a>(&'a self, _: KvAt<'a>) -> Local<'a, Result<Box<dyn DynKv + Send>, String>> {
        Box::pin(ready(Err("no key-value store".to_owned())))
    }
}

/// The store `options` name over `model`, or why it does not open.
pub fn opened<K: StoreKind>(
    options: &K::Options,
    model: &Model,
) -> Result<Box<dyn DynStore + 'static>, String> {
    let kept = RecordOptions::default();
    match pollster::block_on(options.open(Arc::new(Host::new(model)), kept))? {
        Opened::Kept(store) => Ok(store),
        Opened::Posts => Err("it reads posts".to_owned()),
    }
}

/// Each request `model` was asked that `K` does not declare, `METHOD path`.
fn undeclared<K: StoreKind>(model: &Model) -> Vec<String> {
    let mut asked = model.asked();
    asked.retain(|request| {
        let (method, path) = request.split_once(' ').unwrap_or_default();
        let path = path.split('?').next().unwrap_or_default();
        !herald_kinds::declares(K::PERMITS, method, path)
    });
    asked
}

/// Whether the store `options` name passes the conformance suite, in a
/// repository that holds what `holds` says, and rewrites the records
/// `old` an earlier herald kept, each request one its kind declares.
pub fn is_a_store<K: StoreKind>(options: &K::Options, model: &Model, holds: Holds, old: &str) {
    model.state().holds = holds;
    let store = opened::<K>(options, model).unwrap();
    let store = Erased(&*store);
    assert_eq!(pollster::block_on(store_conformance(&store)), Ok(()));
    assert_eq!(undeclared::<K>(model), Vec::<String>::new());
    let old: BTreeMap<String, String> = serde_json::from_str(old).unwrap();
    for graphql in [None, Some(403)] {
        model.state().graphql = graphql;
        model.put(old.clone());
        opened::<K>(options, model).unwrap();
        let left = model.files().into_keys();
        let left: Vec<String> = left.filter(|path| old.contains_key(path)).collect();
        assert_eq!(left, Vec::<String>::new());
        assert_eq!(undeclared::<K>(model), Vec::<String>::new());
        assert_eq!(model.strays(), Vec::<String>::new());
    }
}

/// Whether what keeps the store `options` name from opening is said, and
/// names its kind and never its token.
pub fn says_why_it_does_not_open<K: StoreKind>(options: &K::Options, model: &Model) {
    let old = Value::from(vec!["schedules/k.json"]);
    model.state().answering = Some(("/tree".to_owned(), 403, old));
    let refused = opened::<K>(options, model).err().unwrap();
    let named = format!("the {} store could not be opened: ", K::NAME);
    assert!(refused.starts_with(&named), "{refused}");
    assert!(refused.contains("403"), "{refused}");
    assert!(!refused.contains("hunter2"), "{refused}");
}

/// Whether what the store `options` name writes is on `model`.
pub fn keeps_on<K: StoreKind>(options: &K::Options, model: &Model) {
    let store = opened::<K>(options, model).unwrap();
    pollster::block_on(Erased(&*store).put_pinned(&RouteId::new("r"), "1")).unwrap();
    assert!(model.files().contains_key("_pins/_r%2Ejson/value"));
}
