//! A store a Worker keeps: served by the Worker at its store endpoint to a
//! token `[store] tokens` holds, and reached there from the CLI's layer
//! (ADR-0119).

use herald_compose::Hosting as Layer;

use super::*;

const TOKEN: &str = "store-reader";

fn opened() -> String {
    format!(
        r#"{{"answers":[{{"rows":[],"changed":0}},{{"rows":[],"changed":0}},{{"rows":[],"changed":0}},{{"rows":[[{}]],"changed":0}}]}}"#,
        herald_records::LAYOUT
    )
}

fn loaded(text: &str) -> Config {
    load(
        "herald.toml",
        &format!("version = 1\n{text}"),
        &|_| Err(String::new()),
        &herald_compose::kinds(),
    )
    .unwrap()
}

fn hashed(token: &str) -> String {
    format!("[\"sha256:{}\"]", herald_core::digest(token))
}

fn tokened(store: &str) -> Config {
    loaded(&format!("[store]\n{store}\ntokens = {}\n", hashed(TOKEN)))
}

#[test]
fn an_opener_reaches_a_worker_s_database_at_its_store_endpoint_with_the_store_token() {
    let body: &'static str = Box::leak(opened().into_boxed_str());
    let host = Arc::new(Hosting {
        secrets: FakeSecrets::default().with("WORKER_TOKEN", "t0ken"),
        answers: Answering::of(vec![("/store", body)]),
        ..Hosting::default()
    });
    let fronted = || {
        Arc::new(
            Opener::new(
                Arc::clone(&host),
                Outbound::default(),
                Arc::default(),
                herald_ports::scrubber(herald_config::Log::SCRUB_FROM),
            )
            .fronted("https://herald.example/", "WORKER_TOKEN"),
        )
    };
    for store in ["kind = \"d1\"", "kind = \"durable-object\""] {
        let config = config(store);
        let opened = pollster::block_on(reached(
            fronted(),
            (&config.store, "store"),
            (config.attempts, &Heard::DEAF),
            &every(),
        ))
        .map(|records| records.reads_posts());
        assert_eq!(opened, Ok(false), "{store}");
    }
    let sqlite = config("kind = \"sqlite\"");
    let opened = pollster::block_on(reached(
        fronted(),
        (&sqlite.store, "store"),
        (sqlite.attempts, &Heard::DEAF),
        &every(),
    ));
    assert!(opened.is_ok());
    assert_eq!(
        host.asked(),
        ["Sqlite { file: \"herald.sqlite\", busy: 5s }"]
    );
    let untokened = Arc::new(
        Opener::new(
            Arc::new(Hosting::default()),
            Outbound::default(),
            Arc::default(),
            herald_ports::scrubber(herald_config::Log::SCRUB_FROM),
        )
        .fronted("https://herald.example", "WORKER_TOKEN"),
    );
    let d1 = config("kind = \"d1\"");
    let refused = pollster::block_on(reached(
        untokened,
        (&d1.store, "store"),
        (d1.attempts, &Heard::DEAF),
        &every(),
    ))
    .err();
    assert_eq!(
        refused.as_deref(),
        Some(
            "the d1 store could not be opened: WORKER_TOKEN is not set; the CLI presents it at the Worker's store endpoint"
        )
    );
}

#[test]
fn the_cli_s_layer_reaches_a_worker_s_store_under_server_url_alone() {
    let unaddressed = pollster::block_on(Composed::new(
        Hosting::default(),
        tokened("kind = \"d1\""),
        Layer::Actions,
        Uses::Polls,
        "test",
    ))
    .err()
    .map(|error| error.to_string());
    assert_eq!(
        unaddressed.as_deref(),
        Some(
            "the d1 store a Worker keeps is reached at the Worker's store endpoint under [server] url, which is not set; set it to the Worker's address"
        )
    );
    let body: &'static str = Box::leak(opened().into_boxed_str());
    let addressed =
        loaded("[store]\nkind = \"durable-object\"\n[server]\nurl = \"https://herald.example\"\n");
    let host = Hosting {
        secrets: FakeSecrets::default().with("HERALD_STORE_TOKEN", "t0ken"),
        answers: Answering::of(vec![("/store", body)]),
        ..Hosting::default()
    };
    let composed = pollster::block_on(Composed::new(
        host,
        addressed,
        Layer::Actions,
        Uses::Polls,
        "test",
    ))
    .unwrap();
    assert_eq!(composed.host().asked(), Vec::<String>::new());
}

#[test]
fn a_worker_serves_its_store_to_a_store_token_alone_and_none_where_it_holds_none() {
    let store = |config: Config, uses: Uses| {
        let composed = pollster::block_on(Composed::new(
            Hosting::default(),
            config,
            Layer::Worker,
            uses,
            "test",
        ))
        .unwrap();
        let body = serde_json::to_vec(&serde_json::json!({"statements": [{
            "sql": "SELECT body, epoch, version FROM herald_records WHERE path = ?1",
            "params": ["ledger/a.json"],
            "answers": "rows",
        }]}))
        .unwrap();
        let bearer = format!("Bearer {TOKEN}");
        let inbound = Inbound {
            method: "POST",
            path: "/store",
            query: None,
            headers: &[("Authorization", bearer.as_str())],
            body: &body,
            peer: None,
        };
        let answered =
            pollster::block_on(composed.answer((Route::Store, &[]), &inbound, Admission::Once));
        assert_eq!(composed.keeps(), answered.reply.status == 200);
        (composed.host().asked(), answered.reply.status)
    };
    assert_eq!(
        store(tokened("kind = \"d1\""), Uses::Serves),
        (vec!["D1(\"HERALD_DB\")".to_owned(); 2], 200)
    );
    for (unserved, uses) in [
        (loaded("[store]\nkind = \"d1\"\n"), Uses::Serves),
        (
            loaded(&format!(
                "[store]\nkind = \"durable-object\"\n[status]\ntokens = {}\n",
                hashed(TOKEN)
            )),
            Uses::Serves,
        ),
        (tokened("kind = \"d1\""), Uses::Polls),
    ] {
        let (asked, status) = store(unserved, uses);
        assert_eq!((asked.len(), status), (1, 404), "{asked:?}");
    }
}
