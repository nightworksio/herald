use herald_compose::{EGRESS_GUARDED, Host as _};
use herald_ports::{Answered as _, Answering as _, Base, Outbound, Unread};
use lunarlight_http::{Http as _, Method, Request, UnansweredKind};
use lunarlight_secret::{SecretError, SecretText, Secrets as _};

use lunarlight_egress::{Policy, Proxy};

use super::host::{HELD, Held, WasiHost, direct};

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
        CONFORMANCE_EMPTY | "HELD_EMPTY" | "HELD_EMPTY_PIECED" => Ok(Some(String::new())),
        "GITHUB_REPOSITORY" | "HERALD_ROUND_SECRET" => Ok(Some(format!("held {name}"))),
        "UNREADABLE" => Err("the vault did not answer".to_owned()),
        _ => Ok(None),
    }
}

/// What a host such as Spin keeps in pieces in its key-value store, joined.
fn pieced(name: &str) -> Result<Option<String>, String> {
    match name {
        "APP_KEY" | "GITHUB_REPOSITORY" | "HELD_EMPTY_PIECED" => Ok(Some(format!("pieced {name}"))),
        "PIECED_EMPTY" => Ok(Some(String::new())),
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
            ("HELD_EMPTY_PIECED", "from the environment"),
            ("PIECED_EMPTY", "from the environment"),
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
    let read = |name: &str| wstd::runtime::block_on(host.secrets().get(name));
    let secret = read("HERALD_ROUND_SECRET").unwrap();
    assert_eq!(secret.name(), Some("HERALD_ROUND_SECRET"));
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
fn the_host_waits_with_its_own_timer() {
    let host = hosted();
    wstd::runtime::block_on(
        host.pauser()
            .unwrap()
            .sleep_boxed(std::time::Duration::from_millis(1)),
    );
}

#[test]
fn each_nonce_the_host_gives_is_new() {
    let host = hosted();
    assert_ne!(host.nonce(), host.nonce());
}

#[test]
fn the_host_reads_its_secrets_from_its_environment() {
    let host = hosted();
    let secret = wstd::runtime::block_on(host.secrets().get("GITHUB_REPOSITORY")).unwrap();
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
fn a_public_connection_refuses_a_name_until_the_host_is_said_to_be_guarded_and_a_special_use_name_always()
 {
    let asked = || Request::new(Method::Get, SecretText::plain("https://localhost:9/"));
    let http = hosted()
        .connect(Base::Public, &Outbound::default())
        .unwrap();
    assert!(matches!(
        wstd::runtime::block_on(http.send(asked())),
        Err(error) if error.unanswered() == UnansweredKind::Refused
    ));
    if std::env::var("HERALD_TEST_BASE").is_err() {
        return;
    }
    let guarded = WasiHost::new([(EGRESS_GUARDED.to_owned(), "true".to_owned())], HELD);
    let http = guarded.connect(Base::Public, &Outbound::default()).unwrap();
    assert!(matches!(
        wstd::runtime::block_on(http.send(asked())),
        Err(error) if error.unanswered() == UnansweredKind::Refused
    ));
    let soon = Outbound {
        total: jiff::SignedDuration::from_secs(1),
        ..Outbound::default()
    };
    let http = guarded.connect(Base::Public, &soon).unwrap();
    let public = Request::new(Method::Get, SecretText::plain("https://1.1.1.1:9/"));
    assert!(!matches!(
        wstd::runtime::block_on(http.send(public)),
        Err(error) if error.unanswered() == UnansweredKind::Refused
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
    assert_eq!(answer.whole(), b"POST /said hello");
    assert!(
        answer
            .headers
            .iter()
            .any(|(name, value)| name == "x-fixture" && value.expose().as_str() == "yes")
    );
    let mut little = Request::new(Method::Get, SecretText::plain(format!("{base}/said")));
    little.most = Some(2);
    assert_eq!(
        wstd::runtime::block_on(http.answer(little)),
        Err(Unread::Larger {
            most: 2,
            status: 200
        })
    );
}

#[test]
fn a_secret_no_variable_holds_is_joined_from_its_pieces_before_the_environment() {
    let host = holding();
    let read = |name: &str| {
        wstd::runtime::block_on(host.secrets().get(name)).map(|secret| secret.expose().to_owned())
    };
    assert_eq!(read("APP_KEY"), Ok("pieced APP_KEY".to_owned()));
    assert_eq!(
        read("HELD_EMPTY_PIECED"),
        Ok("pieced HELD_EMPTY_PIECED".to_owned())
    );
    assert_eq!(read("PIECED_EMPTY"), Ok("from the environment".to_owned()));
    assert_eq!(
        read("GITHUB_REPOSITORY"),
        Ok("held GITHUB_REPOSITORY".to_owned())
    );
    assert_eq!(
        read("ENVIRONMENT_ONLY"),
        Ok("from the environment".to_owned())
    );
    assert!(matches!(
        wstd::runtime::block_on(host.secrets().get("TORN")),
        Err(SecretError::Unavailable { reason, .. }) if reason == "the store did not answer"
    ));
    assert_eq!(host.var("APP_KEY"), None);
}

#[test]
fn a_component_s_connection_opens_within_its_whole_total_and_goes_direct() {
    let standard = Policy::STANDARD;
    assert_ne!(Some(standard.connect), standard.total);
    let held = direct(standard.clone());
    assert_eq!(Some(held.connect), standard.total);
    let idle = Policy::STANDARD.idle(lunarlight_clock::Timeout::seconds::<90>());
    assert_eq!(direct(idle.clone().without_total()).connect, idle.idle);
    assert_eq!(held.proxy, Proxy::Direct);
    assert_eq!(
        Policy {
            connect: standard.connect,
            proxy: standard.proxy.clone(),
            ..held
        },
        standard
    );
}
