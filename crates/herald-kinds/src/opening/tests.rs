use std::borrow::Cow;
use std::collections::BTreeMap;
use std::future::ready;

use herald_testing::{FakeClock, FakeKv, FakeSecrets, FakeSigner, ScriptedSql};
use jiff::Timestamp;
use lunarlight_secret::Secrets as _;
use lunarlight_store::{DynSql, Kv as _, Sql as _};

use super::*;

/// A host with the variables and secrets it is given, and nothing else.
pub(crate) struct Bare {
    vars: BTreeMap<String, String>,
    secrets: FakeSecrets,
}

impl Opening for Bare {
    fn connect(&self, base: &str) -> Result<Box<dyn DynHttp + Send>, String> {
        Err(format!("{base} is out of reach"))
    }

    fn var(&self, name: &str) -> Option<Cow<'_, str>> {
        self.vars
            .get(name)
            .map(|value| Cow::Borrowed(value.as_str()))
    }

    fn secrets(&self) -> &dyn DynSecrets {
        &self.secrets
    }

    fn clock(&self) -> Box<dyn Clock + Send> {
        Box::new(FakeClock::at(Timestamp::UNIX_EPOCH))
    }

    fn nonce(&self) -> String {
        "nonce".to_owned()
    }

    fn random(&self) -> Box<dyn Random + Send> {
        Box::new(FakeSigner)
    }

    fn sql<'a>(&'a self, _: SqlAt<'a>) -> Local<'a, Result<Box<dyn DynSql + Send>, String>> {
        Box::pin(ready(Ok(
            Box::new(ScriptedSql::default()) as Box<dyn DynSql + Send>
        )))
    }

    fn kv<'a>(&'a self, _: KvAt<'a>) -> Local<'a, Result<Box<dyn DynKv + Send>, String>> {
        Box::pin(ready(Ok(
            Box::new(FakeKv::default()) as Box<dyn DynKv + Send>
        )))
    }
}

pub(crate) fn bare(vars: &[(&str, &str)]) -> Bare {
    Bare {
        vars: vars
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        secrets: FakeSecrets::default().with("NAMED", "t"),
    }
}

#[test]
fn a_secret_the_platform_does_not_set_says_what_needs_it() {
    let host = bare(&[]);
    assert_eq!(
        pollster::block_on(host.secret("NAMED", "the store pushes with it")),
        Ok(Secret::named("NAMED", "t"))
    );
    assert_eq!(
        pollster::block_on(host.secret("MISSING", "the store pushes with it")),
        Err("MISSING is not set; the store pushes with it".to_owned())
    );
}

#[test]
fn a_host_that_mints_nothing_refuses_a_store_s_app_token() {
    assert_eq!(
        pollster::block_on(bare(&[]).variables_token("variables", "cli/cli")),
        Err(UNMINTED.to_owned())
    );
}

#[test]
fn a_store_s_repository_is_its_own_else_the_run_s() {
    let run = bare(&[(GITHUB_REPOSITORY, "cli/cli")]);
    assert_eq!(
        run.repository(Some("own/repo")),
        Ok(Cow::Borrowed("own/repo"))
    );
    assert_eq!(run.repository(None), Ok(Cow::Borrowed("cli/cli")));
    assert_eq!(
        bare(&[]).repository(None),
        Err("GITHUB_REPOSITORY is not set; name the store's repository, or run herald in the repository's CI".to_owned())
    );
}

#[test]
fn what_a_host_opens_answers_as_the_ports_it_erases() {
    let host = bare(&[]);
    assert_eq!(
        host.connect("https://api.example").err(),
        Some("https://api.example is out of reach".to_owned())
    );
    assert_eq!(host.clock().now(), Timestamp::UNIX_EPOCH);
    assert_eq!(host.nonce(), "nonce");
    assert_eq!(host.random().bytes(16).map(|drawn| drawn.len()), Ok(16));
    let sql = pollster::block_on(host.sql(SqlAt::D1("DB"))).unwrap();
    let unscripted = pollster::block_on(sql.transaction(Vec::new())).unwrap_err();
    assert!(
        unscripted.to_string().ends_with("no answer was scripted"),
        "{unscripted}"
    );
    let kv = pollster::block_on(host.kv(KvAt::DenoKv(None))).unwrap();
    assert_eq!(pollster::block_on(kv.get(&["a".to_owned()])), Ok(None));
    assert_eq!(
        pollster::block_on(kv.list(&["a".to_owned()])),
        Ok(Vec::new())
    );
    let set = pollster::block_on(kv.set_if(&["a".to_owned()], b"v".to_vec(), None))
        .unwrap()
        .unwrap();
    assert_eq!(
        pollster::block_on(kv.delete_if(&["a".to_owned()], set)),
        Ok(true)
    );
    assert_eq!(
        pollster::block_on(host.secrets().get("NAMED")),
        Ok(Secret::named("NAMED", "t"))
    );
}

#[test]
fn a_store_that_cannot_be_opened_says_which() {
    assert_eq!(
        unopened("d1", "refused"),
        "the d1 store could not be opened: refused"
    );
}

#[test]
fn a_database_speaks_postgres_s_sql_where_it_is_postgres_and_sqlite_s_elsewhere() {
    let url = Secret::named("DATABASE_URL", "postgres://db/herald");
    let wait = SignedDuration::from_secs(1);
    assert_eq!(
        SqlAt::Postgres {
            url: &url,
            connect: wait,
            statement: wait,
            answer: wait,
        }
        .dialect(),
        Dialect::Postgres
    );
    for at in [
        SqlAt::Sqlite {
            file: Path::new("herald.sqlite"),
            busy: wait,
        },
        SqlAt::D1("DB"),
        SqlAt::DurableObject {
            binding: "STORE",
            object: "herald",
        },
    ] {
        assert_eq!(at.dialect(), Dialect::Sqlite, "{at:?}");
    }
}
