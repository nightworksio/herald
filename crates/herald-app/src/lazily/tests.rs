#![allow(
    clippy::unused_async_trait_impl,
    reason = "a fake answers at once, and is written as the async trait it fakes"
)]

use std::borrow::Cow;
use std::future::ready;
use std::sync::atomic::{AtomicUsize, Ordering};

use herald_compose::{Hosting, KvAt, SqlAt, kinds};
use herald_config::{Config, Uses, load};
use herald_ports::{Base, Outbound};
use herald_testing::{
    FakeClock, FakeKv, FakeSecrets, FakeSigner, FakeVerifier, ScriptedHttp, ScriptedSql,
};
use lunarlight_rand::{Random, RandomError};

use super::*;
use crate::{Application, HostRequest, Reached};

/// A host made of fakes, which keeps the round secret.
struct Fakes {
    secrets: FakeSecrets,
    clock: FakeClock,
    nonces: AtomicUsize,
}

impl Fakes {
    fn new() -> Self {
        Self {
            secrets: FakeSecrets::default().with("HERALD_ROUND_SECRET", "s3cret"),
            clock: FakeClock::at(jiff::Timestamp::UNIX_EPOCH),
            nonces: AtomicUsize::default(),
        }
    }
}

impl Host for Fakes {
    type Http = Arc<ScriptedHttp>;
    type Secrets = FakeSecrets;
    type Clock = FakeClock;
    type Signer = FakeSigner;
    type Verifier = FakeVerifier;
    type Sql = ScriptedSql;
    type Kv = FakeKv;

    fn connect(&self, _: Base<'_>, _: &Outbound) -> Result<Arc<ScriptedHttp>, String> {
        Ok(Arc::new(ScriptedHttp::new(Vec::new())))
    }

    fn var(&self, _: &str) -> Option<Cow<'_, str>> {
        None
    }

    fn secrets(&self) -> &FakeSecrets {
        &self.secrets
    }

    fn clock(&self) -> &FakeClock {
        &self.clock
    }

    fn signer(&self) -> &FakeSigner {
        &FakeSigner
    }

    fn verifier(&self) -> &FakeVerifier {
        &FakeVerifier
    }

    fn sql(&self, _: SqlAt<'_>) -> impl Future<Output = Result<ScriptedSql, String>> {
        ready(Ok(ScriptedSql::default()))
    }

    fn kv(&self, _: KvAt<'_>) -> impl Future<Output = Result<FakeKv, String>> {
        ready(Ok(FakeKv::default()))
    }

    fn nonce(&self) -> String {
        self.nonces.fetch_add(1, Ordering::Relaxed).to_string()
    }
}

fn config() -> Config {
    let text = "version = 1\n[store]\nkind = \"deno-kv\"\n";
    load("herald.toml", text, &|_| Err(String::new()), &kinds()).unwrap()
}

fn composed() -> Composed<'static, Fakes> {
    let composing = Composed::new(Fakes::new(), config(), Hosting::Node, Uses::Serves, "test");
    pollster::block_on(composing).unwrap()
}

/// A start that fails the first two times.
#[derive(Default)]
struct Starting(AtomicUsize);

impl Composing for Starting {
    type Host = Fakes;

    async fn composed(&self) -> Result<Composed<'static, Fakes>, String> {
        if self.0.fetch_add(1, Ordering::Relaxed) < 2 {
            return Err("the store is down".to_owned());
        }
        Ok(composed())
    }
}

struct Zeros;

impl Random for Zeros {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        bytes.fill(0);
        Ok(())
    }
}

fn reach<E: Engine>(app: &Application<E>, method: &str, target: &str) -> Reached {
    pollster::block_on(app.reach(HostRequest {
        method: method.to_owned(),
        target: target.to_owned(),
        headers: vec![("Authorization".to_owned(), "Bearer s3cret".to_owned())],
        body: Vec::new(),
        peer: None,
        admission: Admission::Once,
    }))
}

#[test]
fn herald_is_composed_by_the_first_request_that_needs_it_and_kept_from_then_on() {
    let app = Application::new(&config(), Lazily::new(Starting::default()), false, Zeros).unwrap();
    let tries = || app.engine().composing.0.load(Ordering::Relaxed);
    let up = reach(&app, "GET", "/healthz");
    assert_eq!(up.response.body(), b"herald is up");
    assert_eq!(tries(), 0);
    for target in ["/hooks/nowhere", "/round/housekeep"] {
        let failed = reach(&app, "POST", target);
        assert_eq!(failed.response.status(), 500, "{target}");
        let why = failed.refused.unwrap();
        assert!(
            why.starts_with("herald could not start: the store is down"),
            "{why}"
        );
        assert!(app.engine().composed().is_none());
    }
    assert_eq!(
        reach(&app, "POST", "/round/housekeep").response.status(),
        200
    );
    assert_eq!(reach(&app, "POST", "/hooks/nowhere").response.status(), 404);
    assert!(app.engine().composed().is_some());
    assert_eq!(tries(), 3);
}

#[test]
fn a_composed_herald_answers_its_application_itself() {
    let app = Application::new(&config(), composed(), false, Zeros).unwrap();
    let up = reach(&app, "GET", "/healthz");
    assert_eq!(up.response.body(), b"herald is up");
    assert_eq!(
        reach(&app, "POST", "/round/housekeep").response.body(),
        b"the round ran"
    );
}
