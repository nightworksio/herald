//! A SQLite database kept behind a herald server's store endpoint: the
//! records reached through it pass the conformance suite every store
//! passes, its compare-and-set as the database's own (ADR-0119).

use herald_native::NativeSqlite;
use herald_ports::{Http, HttpError, Request, Response};
use herald_records::{Behind, Dialect, RecordStore, Served, SqlRecords};
use herald_testing::{keyring_conformance, store_conformance};
use lunarlight_secret::Secret;

const TOKEN: &str = "store-reader";

fn run<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// A store endpoint as an `Http`: each request carrying the token answered
/// from the database it serves, and every other refused.
struct Endpoint {
    sql: NativeSqlite,
}

impl Http for Endpoint {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let bearer = format!("Bearer {TOKEN}");
        let presented = request
            .headers
            .iter()
            .any(|(name, value)| name == "Authorization" && value.expose().as_str() == bearer);
        if !presented {
            return Ok(Response {
                status: 401,
                headers: Vec::new(),
                body: Vec::new(),
            });
        }
        let served = Served {
            sql: &self.sql,
            dialect: Dialect::Sqlite,
        };
        Ok(match served.answer(&request.body).await {
            Ok(body) => Response {
                status: 200,
                headers: Vec::new(),
                body,
            },
            Err(unserved) => Response {
                status: unserved.status(),
                headers: Vec::new(),
                body: unserved.to_string().into_bytes(),
            },
        })
    }
}

fn behind(token: &str) -> Behind<Endpoint> {
    Behind::new(
        Endpoint {
            sql: NativeSqlite::in_memory().unwrap(),
        },
        "https://herald.example/store",
        Secret::named("HERALD_STORE_TOKEN", token),
    )
}

#[test]
fn records_kept_behind_a_store_endpoint_pass_the_suite_every_store_passes() {
    let records = run(SqlRecords::open(behind(TOKEN), Dialect::Sqlite)).unwrap();
    run(store_conformance(&RecordStore::new(records))).unwrap();
    let keys = run(SqlRecords::open(behind(TOKEN), Dialect::Sqlite)).unwrap();
    run(keyring_conformance(&RecordStore::new(keys))).unwrap();
}

#[test]
fn records_behind_a_store_endpoint_are_sealed_as_the_server_s_own_are() {
    let sealed = run(SqlRecords::kept(
        behind(TOKEN),
        Dialect::Sqlite,
        herald_ports::RecordOptions {
            seal: Some(Secret::named("HERALD_STORE_KEY", "a key")),
            ..herald_ports::RecordOptions::default()
        },
    ))
    .unwrap();
    run(store_conformance(&sealed)).unwrap();
}

#[test]
fn a_token_the_endpoint_refuses_opens_no_records() {
    let refused = run(SqlRecords::open(behind("someone-else"), Dialect::Sqlite))
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains(
            "the store endpoint https://herald.example/store answered 401; present a token whose SHA-256 [store] tokens holds"
        ),
        "{refused}"
    );
}
