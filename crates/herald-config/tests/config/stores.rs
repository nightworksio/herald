//! `[store]` read into the store it names, with that store's options.

use herald_config::{ConfiguredStore, load};
use herald_store_sqlite::StoreOptions;

fn store(options: &str) -> Result<ConfiguredStore, String> {
    load(
        "herald.toml",
        &format!("version = 1\n[store]\nkind = \"sqlite\"\n{options}"),
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .map(|config| config.store)
    .map_err(|errors| errors.to_string())
}

#[test]
fn a_sqlite_store_names_its_file_or_keeps_it_beside_the_config() {
    assert_eq!(store(""), Ok(ConfiguredStore::new(StoreOptions::default())));
    assert_eq!(
        store("path = \"/var/lib/herald/records.db\"\n"),
        Ok(ConfiguredStore::new(StoreOptions {
            key: None,
            path: Some("/var/lib/herald/records.db".to_owned()),
            busy: None,
        }))
    );
    let waiting = store("busy = \"30s\"\n").unwrap();
    let Some(options) = waiting.of::<herald_store_sqlite::StoreOptions>() else {
        panic!("expected a sqlite store, got {waiting:?}");
    };
    assert_eq!(options.busy(), jiff::SignedDuration::from_secs(30));
    assert_eq!(store("file = \"x\"\n"), Err("herald.toml:4:1 store.file: unknown field `file`, expected one of `path`, `busy`, `key`".to_owned()));
}

#[test]
fn a_postgres_store_reads_its_connection_url_from_a_secret_it_names() {
    let config = |options: &str| {
        load(
            "herald.toml",
            &format!("version = 1\n[store]\nkind = \"postgres\"\n{options}"),
            &|_| Err(String::new()),
            &crate::common::kinds(),
        )
        .map_err(|errors| errors.to_string())
    };
    let named = config("url = { secret = \"HERALD_POSTGRES_URL\" }\n").unwrap();
    assert_eq!(
        named.store,
        ConfiguredStore::new(herald_store_postgres::StoreOptions {
            key: None,
            url: herald_core::SecretRef {
                secret: "HERALD_POSTGRES_URL".to_owned()
            },
            connect_timeout: None,
            statement_timeout: None,
            answer_timeout: None,
        })
    );
    let Some(defaults) = named.store.of::<herald_store_postgres::StoreOptions>() else {
        panic!("expected a postgres store");
    };
    assert_eq!(
        defaults.connect_timeout(),
        herald_store_postgres::CONNECT_TIMEOUT
    );
    assert_eq!(
        defaults.statement_timeout(),
        herald_store_postgres::STATEMENT_TIMEOUT
    );
    let timed = config(
            "url = { secret = \"HERALD_POSTGRES_URL\" }\nconnect_timeout = \"5s\"\nstatement_timeout = \"2m\"\n",
        )
        .unwrap();
    let Some(timed) = timed.store.of::<herald_store_postgres::StoreOptions>() else {
        panic!("expected a postgres store");
    };
    assert_eq!(timed.connect_timeout(), jiff::SignedDuration::from_secs(5));
    assert_eq!(
        timed.statement_timeout(),
        jiff::SignedDuration::from_mins(2)
    );
    assert_eq!(named.secrets(), ["HERALD_POSTGRES_URL"].into());
    assert_eq!(
        config("").unwrap_err(),
        "herald.toml:2:1 store: missing field `url`; give it, such as url = { secret = \"NAME\" }"
    );
}

#[test]
fn a_postgres_store_waits_five_minutes_for_an_answer_or_as_long_as_it_names_and_no_timeout_is_zero()
{
    let url = "url = { secret = \"HERALD_POSTGRES_URL\" }\n";
    let answer = |options: &str| {
        kind("postgres", &format!("{url}{options}")).map(|config| {
            config
                .store
                .of::<herald_store_postgres::StoreOptions>()
                .map(herald_store_postgres::StoreOptions::answer_timeout)
        })
    };
    assert_eq!(answer(""), Ok(Some(herald_store_postgres::ANSWER_TIMEOUT)));
    assert_eq!(
        answer("answer_timeout = \"90s\"\n"),
        Ok(Some(jiff::SignedDuration::from_secs(90)))
    );
    for key in ["answer_timeout", "statement_timeout", "connect_timeout"] {
        for zero in ["0s", "0ms", "0m"] {
            let refused = answer(&format!("{key} = \"{zero}\"\n")).unwrap_err();
            assert!(refused.contains(key), "{key} = {zero}: {refused}");
        }
    }
}

#[test]
fn a_postgres_store_takes_no_timeout_longer_than_postgres_holds() {
    let url = "url = { secret = \"HERALD_POSTGRES_URL\" }\n";
    let most = kind(
        "postgres",
        &format!("{url}statement_timeout = \"2147483647ms\"\n"),
    )
    .unwrap();
    let Some(most) = most.store.of::<herald_store_postgres::StoreOptions>() else {
        panic!("expected a postgres store");
    };
    assert_eq!(
        most.statement_timeout(),
        lunarlight_store_postgres_dialect::MOST_TIMEOUT_SIGNED
    );
    for key in ["connect_timeout", "statement_timeout", "answer_timeout"] {
        let refused = kind("postgres", &format!("{url}{key} = \"25d\"\n")).unwrap_err();
        assert!(
            refused.contains(&format!(
                "store.{key}: 25d is longer than Postgres holds: a timeout is at most 2147483647ms"
            )),
            "{key}: {refused}"
        );
    }
}

fn kind(kind: &str, options: &str) -> Result<herald_config::Config, String> {
    load(
        "herald.toml",
        &format!("version = 1\n[store]\nkind = \"{kind}\"\n{options}"),
        &|_| Err(String::new()),
        &crate::common::kinds(),
    )
    .map_err(|errors| errors.to_string())
}

#[test]
fn each_serverless_store_takes_its_own_options_and_none_of_another_s() {
    assert_eq!(
        kind("d1", "binding = \"DB\"\n").unwrap().store,
        ConfiguredStore::new(herald_store_d1::StoreOptions {
            key: None,
            binding: Some("DB".to_owned()),
            tokens: Vec::new(),
            token: None,
        })
    );
    assert_eq!(
        kind("durable-object", "object = \"records\"\n")
            .unwrap()
            .store,
        ConfiguredStore::new(herald_store_durable_object::StoreOptions {
            key: None,
            binding: None,
            object: Some("records".to_owned()),
            tokens: Vec::new(),
            token: None,
        })
    );
    assert_eq!(
        kind("deno-kv", "prefix = \"apps/herald\"\n").unwrap().store,
        ConfiguredStore::new(herald_store_deno_kv::StoreOptions {
            key: None,
            path: None,
            prefix: Some("apps/herald".to_owned())
        })
    );
    assert_eq!(
        kind("fastly-kv", "store = \"records\"\n").unwrap().store,
        ConfiguredStore::new(herald_store_fastly_kv::StoreOptions {
            key: None,
            store: Some("records".to_owned()),
            prefix: None,
            tombstone: None
        })
    );
    let refused: Vec<String> = [
        ("d1", "object = \"x\"\n"),
        ("durable-object", "prefix = \"x\"\n"),
        ("deno-kv", "binding = \"x\"\n"),
        ("fastly-kv", "table = \"x\"\n"),
        ("dynamodb", "store = \"x\"\n"),
    ]
    .into_iter()
    .map(|(store, foreign)| kind(store, foreign).unwrap_err())
    .collect();
    assert_eq!(
        refused,
        [
            "herald.toml:4:1 store.object: unknown field `object`, expected one of `binding`, `key`, `tokens`, `token`",
            "herald.toml:4:1 store.prefix: unknown field `prefix`, expected one of `binding`, `object`, `key`, `tokens`, `token`",
            "herald.toml:4:1 store.binding: unknown field `binding`, expected one of `path`, `prefix`, `key`",
            "herald.toml:4:1 store.table: unknown field `table`, expected one of `store`, `prefix`, `key`, `tombstone`",
            "herald.toml:4:1 store.store: unknown field `store`, expected one of `table`, `region`, `endpoint`, `access_key_id`, `secret_access_key`, `session_token`, `key`"
        ]
    );
}

#[test]
fn a_store_tries_a_lost_write_3_times_or_as_many_as_it_says_up_to_12() {
    assert_eq!(kind("sqlite", "").unwrap().attempts.get(), 3);
    assert_eq!(
        kind("sqlite", "attempts = 12\n").unwrap().attempts.get(),
        12
    );
    assert_eq!(
        kind("sqlite", "attempts = 13\n").unwrap_err(),
        "herald.toml:4:12 store.attempts: attempts makes 1 to 12 attempts, not 13"
    );
}

#[test]
fn a_repo_variables_lock_holds_and_waits_as_long_as_it_says_up_to_four_times_its_default() {
    let sealed = "token = { secret = \"T\" }\nkey = { secret = \"K\" }\n";
    let set = kind(
        "repo-variables",
        &format!("{sealed}lock_lease = \"40m\"\nlock_patience = 40\n"),
    )
    .unwrap();
    let options = set
        .store
        .of::<herald_store_repo_variables::StoreOptions>()
        .unwrap();
    assert_eq!(
        options.lock_lease,
        herald_store_repo_variables::LockLease::MOST
    );
    assert_eq!(options.lock_patience.get(), 40);
    assert!(
        kind("repo-variables", &format!("{sealed}lock_lease = \"41m\"\n"))
            .unwrap_err()
            .contains("lock_lease holds at most \"40m\", four times its default, not 41m"),
    );
    assert!(
        kind("repo-variables", &format!("{sealed}lock_patience = 41\n"))
            .unwrap_err()
            .contains("lock_patience waits for 1 to 40 sightings, not 41"),
    );
}

#[test]
fn a_repo_variables_store_writes_with_a_token_or_as_an_app_minting_at_its_own_api() {
    let sealed = "key = { secret = \"K\" }\n";
    let app = "[github_apps.variables]\nclient_id = \"Iv23liABCDEF\"\nprivate_key = { secret = \"HERALD_VARIABLES_KEY\" }\n";
    let config = kind(
        "repo-variables",
        &format!("{sealed}app = \"variables\"\n{app}"),
    )
    .unwrap();
    assert_eq!(
        config.store.app().map(|written| written.app),
        Some("variables")
    );
    assert!(config.secrets_read().contains("HERALD_VARIABLES_KEY"));
    assert!(config.secrets().contains("HERALD_VARIABLES_KEY"));
    for (options, expected) in [
        (
            sealed.to_owned(),
            "store.token: the store writes with token or with app's minted tokens; give one of them",
        ),
        (
            format!("{sealed}token = {{ secret = \"T\" }}\napp = \"variables\"\n{app}"),
            "store.app: the store writes with token or with app's minted tokens; give one of them",
        ),
        (
            format!("{sealed}app = \"elsewhere\"\n{app}"),
            "store.app: no [github_apps.elsewhere] is given; give it, or name one of",
        ),
        (
            format!("{sealed}app = \"variables\"\napi = \"https://ghe.example/api/v3\"\n{app}"),
            "store.app: the App mints its tokens at https://api.github.com, and the store writes at https://ghe.example/api/v3; give the App the store's api, or the store the App's",
        ),
    ] {
        let error = kind("repo-variables", &options).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn a_store_on_a_forge_keeps_its_records_through_an_api_at_a_web_address_alone() {
    let sealed = "key = { secret = \"K\" }\ntoken = { secret = \"T\" }\n";
    for (store, example) in [
        ("git-branch", "https://ghe.example/api/v3"),
        ("repo-variables", "https://ghe.example/api/v3"),
        ("gitlab-branch", "https://gitlab.example/api/v4"),
        ("forgejo-branch", "https://forge.example/api/v1"),
    ] {
        let at = |api: &str| kind(store, &format!("{sealed}api = \"{api}\"\n"));
        for api in [example, "http://forge.internal/api"] {
            assert!(at(api).is_ok(), "{store}: {api}");
        }
        for (api, told) in [
            ("HTTPS://ghe.example", "\"HTTPS://ghe.example\""),
            ("ghe.example", "\"ghe.example\""),
            (
                "https://user:hunter2@ghe.example",
                "an address kept back, as it may hold a password or a token,",
            ),
            (
                "https://ghe.example?token=hunter2",
                "an address kept back, as it may hold a password or a token,",
            ),
        ] {
            let refused = at(api).unwrap_err();
            assert!(
                refused.contains(&format!(
                    "store.api: {told} is not a web address; give the API's base URL, such as {example}"
                )),
                "{refused}"
            );
        }
    }
}

#[test]
fn a_fastly_kv_store_keeps_a_deleted_record_s_mark_as_long_as_it_says() {
    let set = kind("fastly-kv", "tombstone = \"2h\"\n").unwrap();
    let options = set
        .store
        .of::<herald_store_fastly_kv::StoreOptions>()
        .unwrap();
    assert_eq!(options.tombstone(), jiff::SignedDuration::from_hours(2));
}

#[test]
fn a_dynamodb_store_names_its_table_region_and_the_secrets_it_signs_with() {
    let config = kind(
            "dynamodb",
            "table = \"records\"\nregion = \"eu-west-1\"\nendpoint = \"http://localhost:8000\"\naccess_key_id = { secret = \"ID\" }\nsecret_access_key = { secret = \"KEY\" }\n",
        )
        .unwrap();
    let Some(options) = config.store.of::<herald_store_dynamodb::StoreOptions>() else {
        panic!("{:?}", config.store);
    };
    assert_eq!(
        (
            options.table(),
            options.region.as_deref(),
            options.endpoint.as_deref()
        ),
        ("records", Some("eu-west-1"), Some("http://localhost:8000"))
    );
    assert_eq!(config.secrets(), ["AWS_SESSION_TOKEN", "ID", "KEY"].into());
    let unnamed = kind("dynamodb", "").unwrap();
    assert_eq!(
        unnamed.store,
        ConfiguredStore::new(herald_store_dynamodb::StoreOptions::default())
    );
    assert_eq!(
        unnamed.secrets(),
        [
            "AWS_ACCESS_KEY_ID",
            "AWS_SECRET_ACCESS_KEY",
            "AWS_SESSION_TOKEN"
        ]
        .into()
    );
    assert_eq!(
        kind("markers", "").unwrap().store,
        ConfiguredStore::new(herald_store_markers::MarkersOptions {})
    );
}

#[test]
fn a_dynamodb_store_s_region_and_endpoint_are_ones_a_request_can_be_signed_for() {
    for (options, expected) in [
        (
            "region = \"eu_west_1\"\n",
            "store.region: it is no AWS region; write it as AWS names it, in lower-case ASCII letters, digits and `-`, such as \"eu-west-1\"",
        ),
        (
            "endpoint = \"localhost:8000\"\n",
            "store.endpoint: it is not an http:// or https:// URL with a host and with no login, query or fragment; give the endpoint's base URL, such as \"http://localhost:8000\"",
        ),
    ] {
        let error = kind("dynamodb", options).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn a_host_keeps_records_in_every_store_kind_whose_need_it_offers() {
    use herald_kinds::Offer;

    let kinds = crate::common::kinds();
    let http = [
        "dynamodb",
        "git-branch",
        "forgejo-branch",
        "gitlab-branch",
        "markers",
        "repo-variables",
    ];
    assert_eq!(
        kinds.store_kinds_offered(|offer| offer == Offer::Http),
        http
    );
    assert_eq!(
        kinds.store_kinds_offered(|offer| matches!(offer, Offer::Http | Offer::Sqlite)),
        [
            "sqlite",
            "dynamodb",
            "git-branch",
            "forgejo-branch",
            "gitlab-branch",
            "markers",
            "repo-variables"
        ]
    );
    assert_eq!(kinds.store_kinds_offered(|_| true), kinds.store_kinds());
}

#[test]
fn a_worker_s_store_takes_tokens_of_its_own_for_its_store_endpoint() {
    let written = format!("sha256:{}", herald_core::digest("store-reader"));
    let tokened = kind("d1", &format!("tokens = [\"{written}\"]\n")).unwrap();
    let fronted = tokened.store.fronted().unwrap();
    assert_eq!(
        fronted.tokens,
        [herald_core::TokenHash::new(&written).unwrap()]
    );
    assert_eq!(fronted.token, "HERALD_STORE_TOKEN");
    let unwritten = kind("durable-object", "tokens = [\"store-reader\"]\n").unwrap_err();
    assert!(
        unwritten.contains("a token is written sha256: and its SHA-256 in 64 lowercase hex digits, as herald token prints it"),
        "{unwritten}"
    );
    let shared = kind(
        "d1",
        &format!("tokens = [\"{written}\"]\n[status]\ntokens = [\"{written}\"]\n"),
    )
    .unwrap_err();
    assert!(
        shared.contains("store.tokens lists this token too; give the status page a token of its own, as herald token status prints it"),
        "{shared}"
    );
}
