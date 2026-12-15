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
