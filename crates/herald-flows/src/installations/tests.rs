use std::num::NonZeroUsize;

use herald_ports::Scrubs as _;

use super::*;

const TOKEN: &str = "ghs_minted-installation-token";

fn minting() -> Minting {
    Minting {
        app: "merger".to_owned(),
        issuer: "Iv23liMerger".to_owned(),
        api: "https://api.github.com".to_owned(),
        key: Secret::named("HERALD_MERGER_KEY", "the App's key"),
        target: Target::of(Installation::Fixed(3)),
        sources: Vec::new(),
        minted: Arc::default(),
        held: Arc::default(),
        stored: false,
        scrubber: None,
    }
}

fn token() -> InstallationToken {
    InstallationToken {
        token: Secret::named("github_apps.merger", TOKEN),
        expires: "2099-01-01T00:00:00Z".parse().unwrap(),
        installation: 3,
        app: Some(40),
    }
}

fn scrubber() -> Learned {
    herald_ports::scrubber(NonZeroUsize::new(8).unwrap())
}

#[test]
fn a_token_held_is_known_to_the_scrubber_it_was_given_until_it_expires() {
    let scrubber = scrubber();
    let mut minting = minting();
    minting.scrubbing(Some(scrubber.clone()));
    minting.hold(token(), None);
    assert!(!scrubber.scrubbed(&format!("read {TOKEN}")).contains(TOKEN));
}

#[test]
fn a_token_for_a_repository_s_variables_is_the_one_github_minted_until_it_expires() {
    let app = GithubApp {
        issuer: "Iv23liABCDEF".to_owned(),
        private_key: herald_core::SecretRef {
            secret: "HERALD_VARIABLES_KEY".to_owned(),
        },
        api: "https://api.github.com".to_owned(),
        webhook: None,
        store_token: false,
    };
    let answered = |status, body: &str| {
        lunarlight_http::Response::new(
            status,
            lunarlight_http::Headers::new(),
            body.as_bytes().to_vec(),
        )
    };
    let http = herald_testing::ScriptedHttp::new(vec![
        answered(200, r#"{"id":42}"#),
        answered(
            201,
            r#"{"token":"ghs_minted","expires_at":"1970-01-01T01:00:00Z","permissions":{"actions_variables":"write"},"repositories":[{"id":1,"name":"cli","full_name":"cli/cli"}]}"#,
        ),
    ]);
    let key = Secret::named("HERALD_VARIABLES_KEY", herald_testing::rsa_pem(2));
    let (token, expires) = pollster::block_on(variables_token(
        ("variables", &app, key),
        "cli/cli",
        (&herald_testing::FakeMacs, &http),
        Timestamp::UNIX_EPOCH,
    ))
    .unwrap();
    assert_eq!(token.expose(), "ghs_minted");
    assert_eq!(expires, "1970-01-01T01:00:00Z".parse().unwrap());
}
