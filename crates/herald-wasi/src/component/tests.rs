use herald_compose::{EGRESS_GUARDED, Host as _};
use herald_ports::{
    Base, Http as _, HttpError, Method, Outbound, Request, SecretError, SecretText, Secrets as _,
};

use super::host::{HELD, Held, WasiHost, joined};

fn hosted() -> WasiHost {
    WasiHost::new(
        [
            ("GITHUB_REPOSITORY".to_owned(), "cli/cli".to_owned()),
            ("EMPTY".to_owned(), String::new()),
        ],
        HELD,
    )
}

/// What a host such as Spin holds beside its environment, the host
/// suite's variable and secret among them.
fn held(name: &str) -> Result<Option<String>, String> {
    use herald_compose::{CONFORMANCE_EMPTY, CONFORMANCE_SECRET, CONFORMANCE_VAR, CONFORMS};

    match name {
        CONFORMANCE_VAR | CONFORMANCE_SECRET => Ok(Some(CONFORMS.to_owned())),
        CONFORMANCE_EMPTY | "HELD_EMPTY" => Ok(Some(String::new())),
        "GITHUB_REPOSITORY" | "HERALD_ROUND_SECRET" => Ok(Some(format!("held {name}"))),
        "UNREADABLE" => Err("the vault did not answer".to_owned()),
        _ => Ok(None),
    }
}

/// What a host such as Spin keeps in pieces in its key-value store, joined.
fn pieced(name: &str) -> Result<Option<String>, String> {
    match name {
        "APP_KEY" | "GITHUB_REPOSITORY" => Ok(Some(format!("pieced {name}"))),
        "TORN" => Err("the store did not answer".to_owned()),
        _ => Ok(None),
    }
}

fn holding() -> WasiHost {
    WasiHost::new(
        [
            ("GITHUB_REPOSITORY", "cli/cli"),
            ("HERALD_ROUND_SECRET", "from the environment"),
            ("HELD_EMPTY", "from the environment"),
            ("UNREADABLE", "from the environment"),
            ("ENVIRONMENT_ONLY", "from the environment"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned())),
        Held {
            variables: Some(held),
            pieces: Some(pieced),
        },
    )
}

#[test]
fn a_variable_the_host_holds_comes_before_its_environment_which_gives_the_rest() {
    let host = holding();
    assert_eq!(
        host.var("GITHUB_REPOSITORY").as_deref(),
        Some("held GITHUB_REPOSITORY")
    );
    assert_eq!(
        host.var("GITHUB_REPOSITORY").as_deref(),
        Some("held GITHUB_REPOSITORY")
    );
    assert_eq!(
        host.var("HELD_EMPTY").as_deref(),
        Some("from the environment")
    );
    assert_eq!(
        host.var("UNREADABLE").as_deref(),
        Some("from the environment")
    );
    assert_eq!(
        host.var("ENVIRONMENT_ONLY").as_deref(),
        Some("from the environment")
    );
    assert_eq!(host.var("UNSET").as_deref(), None);
}

#[test]
fn a_secret_the_host_holds_comes_before_its_environment_and_one_it_cannot_read_is_named() {
    let host = holding();
    let read = |name: &str| wstd::runtime::block_on(host.secrets().secret(name));
    let secret = read("HERALD_ROUND_SECRET").unwrap();
    assert_eq!(secret.name(), "HERALD_ROUND_SECRET");
    assert_eq!(secret.expose(), "held HERALD_ROUND_SECRET");
    assert_eq!(read("HELD_EMPTY").unwrap().expose(), "from the environment");
    assert_eq!(
        read("ENVIRONMENT_ONLY").unwrap().expose(),
        "from the environment"
    );
    assert_eq!(
        read("UNREADABLE"),
        Err(SecretError::Unavailable {
            name: "UNREADABLE".to_owned(),
            reason: "the vault did not answer".to_owned(),
        })
    );
    assert_eq!(
        read("UNSET"),
        Err(SecretError::Missing {
            name: "UNSET".to_owned(),
        })
    );
}

#[test]
fn a_host_holding_its_variables_beside_its_environment_passes_the_host_suite() {
    let host = WasiHost::new(
        Vec::new(),
        Held {
            variables: Some(held),
            pieces: None,
        },
    );
    assert_eq!(
        wstd::runtime::block_on(herald_compose::host_conformance(&host)),
        Ok(())
    );
}

#[test]
fn the_host_gives_its_variables_and_refuses_a_database() {
    let host = hosted();
    assert_eq!(host.var("GITHUB_REPOSITORY").as_deref(), Some("cli/cli"));
    assert_eq!(host.var("EMPTY").as_deref(), None);
    assert_eq!(host.var("UNSET").as_deref(), None);
    assert!(wstd::runtime::block_on(host.kv(herald_compose::KvAt::DenoKv(None))).is_err());
}

#[test]
fn the_host_passes_the_host_suite() {
    use herald_compose::{
        CONFORMANCE_EMPTY, CONFORMANCE_SECRET, CONFORMANCE_VAR, CONFORMS, host_conformance,
    };

    let host = WasiHost::new(
        [
            (CONFORMANCE_VAR, CONFORMS),
            (CONFORMANCE_EMPTY, ""),
            (CONFORMANCE_SECRET, CONFORMS),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned())),
        HELD,
    );
    assert_eq!(wstd::runtime::block_on(host_conformance(&host)), Ok(()));
}

#[test]
fn each_nonce_the_host_gives_is_new() {
    let host = hosted();
    assert_ne!(host.nonce(), host.nonce());
}

#[test]
fn the_host_reads_its_secrets_from_its_environment() {
    let host = hosted();
    let secret = wstd::runtime::block_on(host.secrets().secret("GITHUB_REPOSITORY")).unwrap();
    assert_eq!(secret.expose(), "cli/cli");
}

#[test]
fn a_connection_refuses_what_it_may_not_reach() {
    let http = hosted()
        .connect(Base::At("https://discord.com/api"), &Outbound::default())
        .unwrap();
    let elsewhere = Request::new(Method::Get, SecretText::plain("https://example.org/"));
    assert!(wstd::runtime::block_on(http.send(elsewhere)).is_err());
    assert!(
        hosted()
            .connect(Base::At("not a url"), &Outbound::default())
            .is_err()
    );
}

#[test]
fn a_public_connection_refuses_a_name_until_the_host_is_said_to_be_guarded() {
    let asked = || Request::new(Method::Get, SecretText::plain("https://localhost:9/"));
    let http = hosted()
        .connect(Base::Public, &Outbound::default())
        .unwrap();
    assert!(matches!(
        wstd::runtime::block_on(http.send(asked())),
        Err(HttpError::Refused { .. })
    ));
    if std::env::var("HERALD_TEST_BASE").is_err() {
        return;
    }
    let guarded = WasiHost::new([(EGRESS_GUARDED.to_owned(), "true".to_owned())], VARIABLES);
    let http = guarded.connect(Base::Public, &Outbound::default()).unwrap();
    assert!(!matches!(
        wstd::runtime::block_on(http.send(asked())),
        Err(HttpError::Refused { .. })
    ));
}

#[test]
fn a_connection_fetches_what_it_may_reach_and_reads_no_further_than_asked() {
    let Ok(base) = std::env::var("HERALD_TEST_BASE") else {
        return;
    };
    let http = hosted()
        .connect(Base::At(&base), &Outbound::default())
        .unwrap();
    let mut asked = Request::new(Method::Post, SecretText::plain(format!("{base}/said")));
    asked.body = b"hello".to_vec();
    let answer = wstd::runtime::block_on(http.send(asked)).unwrap();
    assert_eq!(answer.status, 200);
    assert_eq!(answer.body, b"POST /said hello");
    assert!(
        answer
            .headers
            .iter()
            .any(|(name, value)| name == "x-fixture" && value == "yes")
    );
    let mut little = Request::new(Method::Get, SecretText::plain(format!("{base}/said")));
    little.most = 2;
    assert!(wstd::runtime::block_on(http.send(little)).is_err());
}

#[test]
fn a_secret_no_variable_holds_is_joined_from_its_pieces_before_the_environment() {
    let host = holding();
    let read = |name: &str| {
        wstd::runtime::block_on(host.secrets().secret(name))
            .map(|secret| secret.expose().to_owned())
    };
    assert_eq!(read("APP_KEY"), Ok("pieced APP_KEY".to_owned()));
    assert_eq!(
        read("GITHUB_REPOSITORY"),
        Ok("held GITHUB_REPOSITORY".to_owned())
    );
    assert_eq!(
        read("ENVIRONMENT_ONLY"),
        Ok("from the environment".to_owned())
    );
    assert!(matches!(
        wstd::runtime::block_on(host.secrets().secret("TORN")),
        Err(SecretError::Unavailable { reason, .. }) if reason == "the store did not answer"
    ));
    assert_eq!(host.var("APP_KEY"), None);
}

#[test]
fn pieces_are_joined_in_order_up_to_the_first_missing_one() {
    let kept = |count: usize| {
        move |key: &str| -> Result<Option<Vec<u8>>, String> {
            let index: usize = key
                .rsplit_once('.')
                .and_then(|(_, index)| index.parse().ok())
                .unwrap_or(0);
            Ok((1..=count)
                .contains(&index)
                .then(|| format!("{index},").into_bytes()))
        }
    };
    assert_eq!(joined("herald_app_key", kept(0)), Ok(None));
    assert_eq!(
        joined("herald_app_key", kept(3)),
        Ok(Some("1,2,3,".to_owned()))
    );
    assert_eq!(
        joined("herald_app_key", kept(16)).map(|text| text.map(|text| text.matches(',').count())),
        Ok(Some(16))
    );
    assert_eq!(
        joined("herald_app_key", kept(17)),
        Err("herald_app_key is kept in more than 16 pieces".to_owned())
    );
    let mut asked = Vec::new();
    let _ = joined("herald_app_key", |key| {
        asked.push(key.to_owned());
        Ok((key != "herald_app_key.3").then(|| b"-".to_vec()))
    });
    assert_eq!(
        asked,
        ["herald_app_key.1", "herald_app_key.2", "herald_app_key.3"]
    );
    assert_eq!(
        joined("herald_app_key", |_| Ok(Some(vec![0xff]))),
        Err("herald_app_key is kept in more than 16 pieces".to_owned())
    );
    assert_eq!(
        joined("herald_app_key", |key| Ok(
            (key == "herald_app_key.1").then(|| vec![0xff])
        )),
        Err("the pieces of herald_app_key do not join into UTF-8 text".to_owned())
    );
    assert_eq!(
        joined("herald_app_key", |_| Err(
            "the store did not answer".to_owned()
        )),
        Err("the store did not answer".to_owned())
    );
}
