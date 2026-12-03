//! `[status]`: the operator's status page, off where absent, served with
//! a proxy's identity alone, and its JSON read by tokens of its own
//! (ADR-0099).

use std::num::NonZeroUsize;

use herald_config::{Status, StatusAccess, StatusProxy, load};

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
    let off = loaded("[status]\naccess = \"sign-in\"\n").unwrap();
    assert_eq!((off.serve, off.access), (false, StatusAccess::SignIn));
}

#[test]
fn a_page_served_by_sign_in_does_not_load_and_one_served_by_link_does() {
    let said = loaded("[status]\nserve = true\naccess = \"sign-in\"\n").unwrap_err();
    assert!(
        said.contains(
            "status.access: herald serves the status page with access = \"link\" or \"proxy\"; set access to one of them, or set serve to false"
        ),
        "{said}"
    );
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
