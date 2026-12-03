//! `[status]`: the operator's status page, off where absent, served by
//! link, with a proxy's identity or by the forge's sign-in, and its JSON
//! read by tokens of its own (ADR-0099).

use std::num::NonZeroUsize;

use herald_config::{Status, StatusAccess, StatusProxy, StatusSignIn, load};
use herald_core::{SecretRef, SourceName};
use jiff::SignedDuration;

const EXAMPLE: &str = r#"version = 1

[store]
kind = "sqlite"

[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[sources.gate]
kind = "github"
repository = "nightworksio/php-mutation-gate"

[[routes]]
id = "releases"
sources = ["gate"]
destination = "discord"
channel = "1566200000000000100"
template = "release"

[templates.release]
title = "{{ event.project }}"
body = "{{ event.body }}"
"#;

fn nothing(name: &str) -> Result<String, String> {
    Err(format!("{name}: no such file"))
}

fn loaded(status: &str) -> Result<Status, String> {
    load(
        "herald.toml",
        &format!("{EXAMPLE}\n{status}"),
        &nothing,
        &crate::common::kinds(),
    )
    .map(|config| config.status)
    .map_err(|errors| errors.to_string())
}

fn hash(digit: char) -> String {
    format!("sha256:{}", digit.to_string().repeat(64))
}

const PROXY: &str =
    "[status.proxy]\nheader = \"X-Forwarded-User\"\nfrom = [\"10.0.0.2\", \"::1\"]\n";

#[test]
fn a_config_naming_no_status_page_serves_none() {
    let status = loaded("").unwrap();
    assert_eq!(status, Status::default());
    assert_eq!(
        status,
        Status {
            serve: false,
            access: StatusAccess::Link,
            tokens: Vec::new(),
            most: NonZeroUsize::new(200).unwrap(),
        }
    );
}

#[test]
fn a_page_served_through_a_proxy_reads_its_header_addresses_tokens_and_bound() {
    let status = loaded(&format!(
        "[status]\nserve = true\naccess = \"proxy\"\nmost = 50\ntokens = [\"{}\", \"{}\"]\n{PROXY}",
        hash('a'),
        hash('b')
    ))
    .unwrap();
    assert_eq!(
        status,
        Status {
            serve: true,
            access: StatusAccess::Proxy(StatusProxy {
                header: "X-Forwarded-User".to_owned(),
                from: vec!["10.0.0.2".parse().unwrap(), "::1".parse().unwrap()],
            }),
            tokens: vec!["a".repeat(64), "b".repeat(64)],
            most: NonZeroUsize::new(50).unwrap(),
        }
    );
}

const SIGN_IN: &str = "[status]\nserve = true\naccess = \"sign-in\"\n[status.sign_in]\nsource = \"gate\"\nclient_id = \"Iv23liStatus\"\n";

const URL: &str = "[server]\nurl = \"https://herald.example\"\n";

#[test]
fn a_page_served_by_sign_in_offers_the_device_flow_alone_for_an_hour_where_it_says_nothing() {
    let status = loaded(SIGN_IN).unwrap();
    assert_eq!(
        status.access,
        StatusAccess::SignIn(StatusSignIn {
            source: SourceName::new("gate"),
            client_id: "Iv23liStatus".to_owned(),
            client_secret: None,
            web: None,
            device: true,
            redirect: false,
            signed_in_for: SignedDuration::from_hours(1),
        })
    );
    assert!(status.serve);
}

#[test]
fn a_page_served_by_sign_in_reads_its_redirect_secret_web_root_and_life() {
    let status = loaded(&format!(
        "{SIGN_IN}client_secret = {{ secret = \"HERALD_STATUS_SECRET\" }}\nweb = \"https://ghe.example/\"\nflows = [\"redirect\", \"device\"]\nsigned_in_for = \"24h\"\n{URL}"
    ))
    .unwrap();
    assert_eq!(
        status.access,
        StatusAccess::SignIn(StatusSignIn {
            source: SourceName::new("gate"),
            client_id: "Iv23liStatus".to_owned(),
            client_secret: Some(SecretRef {
                secret: "HERALD_STATUS_SECRET".to_owned(),
            }),
            web: Some("https://ghe.example/".to_owned()),
            device: true,
            redirect: true,
            signed_in_for: SignedDuration::from_hours(24),
        })
    );
    let config = load(
        "herald.toml",
        &format!(
            "{EXAMPLE}\n{SIGN_IN}client_secret = {{ secret = \"HERALD_STATUS_SECRET\" }}\nflows = [\"redirect\"]\n{URL}"
        ),
        &nothing,
        &crate::common::kinds(),
    )
    .unwrap();
    assert!(config.presses());
    assert!(config.secrets().contains("HERALD_STATUS_SECRET"));
    assert!(
        !config
            .secrets_used(herald_config::Uses::Polls)
            .contains("HERALD_STATUS_SECRET")
    );
    let redirected = loaded(&format!(
        "{SIGN_IN}client_secret = {{ secret = \"HERALD_STATUS_SECRET\" }}\nflows = [\"redirect\"]\nsigned_in_for = \"5m\"\n{URL}"
    ))
    .unwrap();
    let StatusAccess::SignIn(sign_in) = redirected.access else {
        panic!("{:?}", redirected.access);
    };
    assert_eq!(
        (sign_in.device, sign_in.redirect, sign_in.signed_in_for),
        (false, true, SignedDuration::from_mins(5))
    );
}

#[test]
fn each_mistake_in_a_sign_in_is_named_by_its_key() {
    let feed = "[sources.blog]\nkind = \"feed\"\nurl = \"https://blog.example/feed.xml\"\n";
    for (status, said) in [
        (
            "[status]\naccess = \"sign-in\"\n".to_owned(),
            "status.access: a page read by sign-in names the forge source viewers sign in through",
        ),
        (
            "[status]\n[status.sign_in]\nsource = \"gate\"\nclient_id = \"Iv23liStatus\"\n"
                .to_owned(),
            "status.sign_in: a sign-in is read only where access is \"sign-in\"",
        ),
        (
            format!("{SIGN_IN}{PROXY}"),
            "status.proxy: a proxy is read only where access is \"proxy\"",
        ),
        (
            SIGN_IN.replace("\"gate\"", "\"nowhere\""),
            "status.sign_in.source: \"nowhere\" is no source of this config",
        ),
        (
            format!("{}{feed}", SIGN_IN.replace("\"gate\"", "\"blog\"")),
            "status.sign_in: the status page's sign-in is through a GitHub or GitLab source alone",
        ),
        (
            SIGN_IN.replace("Iv23liStatus", "Iv23 li"),
            "status.sign_in: [status] sign_in.client_id is no client id",
        ),
        (
            format!("{SIGN_IN}web = \"http://ghe.example\"\n"),
            "status.sign_in.web: viewers sign in over https alone",
        ),
        (
            format!("{SIGN_IN}flows = []\n"),
            "status.sign_in.flows: offer at least one way to sign in",
        ),
        (
            format!("{SIGN_IN}flows = [\"redirect\"]\n{URL}"),
            "status.sign_in.client_secret: the redirect exchanges the forge's code with the client secret",
        ),
        (
            format!(
                "{SIGN_IN}flows = [\"redirect\"]\nclient_secret = {{ secret = \"HERALD_STATUS_SECRET\" }}\n"
            ),
            "status.sign_in.flows: the redirect sends the viewer back to /herald/status/signed-in under [server] url",
        ),
        (
            format!("{SIGN_IN}client_secret = {{ secret = \"HERALD_STATUS_SECRET\" }}\n"),
            "status.sign_in.client_secret: the client secret is read only where flows offers \"redirect\"",
        ),
        (
            format!("{SIGN_IN}signed_in_for = \"4m\"\n"),
            "status.sign_in.signed_in_for: a viewer stays signed in from \"5m\" to \"24h\"",
        ),
        (
            format!("{SIGN_IN}signed_in_for = \"25h\"\n"),
            "status.sign_in.signed_in_for: a viewer stays signed in from \"5m\" to \"24h\"",
        ),
    ] {
        let errors = loaded(&status).unwrap_err();
        assert!(errors.contains(said), "{status}\n{errors}");
    }
}

#[test]
fn a_page_served_by_link_loads() {
    for status in [
        "[status]\nserve = true\n",
        "[status]\nserve = true\naccess = \"link\"\n",
    ] {
        let linked = loaded(status).unwrap();
        assert_eq!((linked.serve, linked.access), (true, StatusAccess::Link));
    }
}

#[test]
fn each_mistake_in_the_status_table_is_named_by_its_key() {
    for (status, said) in [
        (
            "[status]\naccess = \"proxy\"\n".to_owned(),
            "status.access: a page read through a proxy names it",
        ),
        (
            format!("[status]\naccess = \"link\"\n{PROXY}"),
            "status.proxy: a proxy is read only where access is \"proxy\"",
        ),
        (
            "[status]\naccess = \"proxy\"\n[status.proxy]\nheader = \"X User\"\nfrom = [\"10.0.0.2\"]\n".to_owned(),
            "status.proxy.header: \"X User\" is no header's name",
        ),
        (
            "[status]\naccess = \"proxy\"\n[status.proxy]\nheader = \"X-User\"\nfrom = []\n".to_owned(),
            "status.proxy.from: name each address the proxy sends from",
        ),
        (
            "[status]\naccess = \"proxy\"\n[status.proxy]\nheader = \"X-User\"\nfrom = [\"proxy.example\"]\n".to_owned(),
            "status.proxy.from: \"proxy.example\" is no IP address",
        ),
        (
            "[status]\ntokens = [\"status-token\"]\n".to_owned(),
            "status.tokens: a token is written sha256: and its SHA-256",
        ),
        (
            format!("[status]\ntokens = [\"{0}\", \"{0}\"]\n", hash('c')),
            "status.tokens: this token is listed twice",
        ),
        (
            format!(
                "[status]\ntokens = [\"{0}\"]\n[apps.ci]\nprojects = [\"herald\"]\ntokens = [\"{0}\"]\n[[routes]]\nid = \"deploys\"\nsources = [\"ci\"]\ndestination = \"discord\"\nchannel = \"1566200000000000200\"\ntemplate = \"release\"\n",
                hash('d')
            ),
            "status.tokens: apps.ci.tokens lists this token too",
        ),
        (
            "[status]\nmost = 2001\n".to_owned(),
            "status.most: make it at most 2000",
        ),
    ] {
        let errors = loaded(&status).unwrap_err();
        assert!(errors.contains(said), "{status}\n{errors}");
    }
    assert_eq!(
        loaded("[status]\nmost = 2000\n").unwrap().most.get(),
        Status::MOST_ALLOWED
    );
}
