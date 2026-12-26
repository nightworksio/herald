//! A store's GitHub App token, minted through the opener and held while
//! it is good for more than [`herald_flows::MINTED_AHEAD`] (ADR-0118).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use herald_compose::Opener;
use herald_config::GithubApp;
use herald_core::SecretRef;
use herald_kinds::Opening;
use herald_ports::Outbound;
use herald_testing::FakeSecrets;
use jiff::SignedDuration;

use super::Hosting;
use super::answering::Answering;

/// The App `variables`, its key in the secret `key`.
fn app(key: &str) -> GithubApp {
    GithubApp {
        issuer: "Iv23liABCDEF".to_owned(),
        private_key: SecretRef {
            secret: key.to_owned(),
        },
        api: "https://api.github.com".to_owned(),
        webhook: None,
        store_token: false,
    }
}

#[test]
fn a_store_s_token_is_minted_once_and_again_once_it_is_good_for_minutes_alone() {
    let host = Arc::new(Hosting {
        secrets: FakeSecrets::default()
            .with("HERALD_VARIABLES_KEY", &herald_testing::rsa_pem(2))
            .with("BAD", "key"),
        answers: Answering::of(vec![
            ("/repos/cli/cli/installation", r#"{"id":42}"#),
            (
                "/access_tokens",
                r#"{"token":"ghs_minted","expires_at":"1970-01-01T01:00:00Z","permissions":{"actions_variables":"write"},"repositories":[{"id":1,"name":"cli","full_name":"cli/cli"}]}"#,
            ),
        ]),
        ..Hosting::default()
    });
    let made = Arc::new(AtomicUsize::new(0));
    let opener = Opener::new(
        Arc::clone(&host),
        Outbound::default(),
        Arc::clone(&made),
        herald_ports::scrubber(herald_config::Log::SCRUB_FROM),
    )
    .minting(BTreeMap::from([
        ("variables".to_owned(), app("HERALD_VARIABLES_KEY")),
        ("unset".to_owned(), app("HERALD_UNSET_KEY")),
        ("unsigned".to_owned(), app("BAD")),
    ]));
    let token = |app: &str, repository: &str| {
        pollster::block_on(opener.variables_token(app, repository))
            .map(|token| token.expose().to_owned())
    };
    assert_eq!(token("variables", "cli/cli"), Ok("ghs_minted".to_owned()));
    assert_eq!(made.load(Ordering::SeqCst), 2);
    host.clock
        .advance(SignedDuration::from_mins(55) - SignedDuration::from_secs(1));
    assert_eq!(token("variables", "cli/cli"), Ok("ghs_minted".to_owned()));
    assert_eq!(made.load(Ordering::SeqCst), 2);
    host.clock.advance(SignedDuration::from_secs(1));
    assert_eq!(token("variables", "cli/cli"), Ok("ghs_minted".to_owned()));
    assert_eq!(made.load(Ordering::SeqCst), 4);
    assert_eq!(
        token("elsewhere", "cli/cli"),
        Err("no [github_apps.elsewhere] is given; name one the config gives".to_owned())
    );
    assert_eq!(
        token("unset", "cli/cli"),
        Err(
            "HERALD_UNSET_KEY is not set; the GitHub App unset signs the store's tokens with it"
                .to_owned()
        )
    );
    assert!(
        token("unsigned", "cli/cli").unwrap_err().starts_with(
            "the GitHub App unsigned minted no token for the repository's variables: "
        )
    );
    assert!(
        token("variables", "cli/none").unwrap_err().starts_with(
            "the GitHub App variables minted no token for the repository's variables: "
        )
    );
}
