use herald_kinds::{Credential, Fault, Permit, SourceConfig, SourceKind, declares};
use herald_ports::Secret;
use herald_testing::{ScriptedHttp, undeclared, unwritten};

use crate::Declared;

use super::*;

fn named(package: &str, token: Option<&str>) -> RegistryOptions {
    RegistryOptions {
        package: Some(package.to_owned()),
        token: token.map(|secret| SecretRef {
            secret: secret.to_owned(),
        }),
        backfill: 3,
        ..RegistryOptions::default()
    }
}

fn options(token: Option<&str>) -> RegistryOptions {
    named("left-pad", token)
}

#[test]
fn each_registry_is_a_kind_of_source_named_as_the_config_spells_it() {
    assert_eq!(
        [
            PackagistKind::NAME,
            CratesIoKind::NAME,
            NpmKind::NAME,
            DockerHubKind::NAME
        ],
        ["packagist", "crates-io", "npm", "docker-hub"]
    );
    for (checked, registry) in [
        (
            PackagistKind::checked(named("vendor/name", None)),
            Registry::Packagist,
        ),
        (CratesIoKind::checked(options(None)), Registry::CratesIo),
        (NpmKind::checked(options(Some("NPM_TOKEN"))), Registry::Npm),
        (
            DockerHubKind::checked(named("library/nginx", None)),
            Registry::DockerHub,
        ),
    ] {
        let source = checked.unwrap();
        assert_eq!(source.registry, registry);
        assert_eq!(source.kind(), registry.kind());
        assert_eq!(source.moving_tags(), registry.moving_tags());
        assert!(source.origins());
    }
}

#[test]
fn a_token_a_registry_does_not_take_keeps_the_source_out_at_its_key() {
    assert_eq!(
        CratesIoKind::checked(options(Some("TOKEN"))).unwrap_err(),
        Fault::at(
            "token",
            "the registry \"crates-io\" takes no token; remove token"
        )
    );
    let unnamed = RegistryOptions {
        package: Some(String::new()),
        ..options(None)
    };
    assert_eq!(
        NpmKind::checked(unnamed.clone()).unwrap_err(),
        Fault::here(unnamed.check(Registry::Npm).unwrap_err())
    );
}

#[test]
fn a_registry_source_names_its_token_and_polls_its_package() {
    let source = NpmKind::checked(options(Some("NPM_TOKEN"))).unwrap();
    assert_eq!(
        source.secret_refs(),
        vec![&SecretRef {
            secret: "NPM_TOKEN".to_owned()
        }]
    );
    assert_eq!(source.kinds(), &[Kind::PACKAGE_VERSION]);
    assert_eq!(source.backfill(), 3);
    assert_eq!(source.scheme(), None);
    let herald_kinds::Polling::One(poll) = source.poller(None, false) else {
        panic!("a source of one is polled as one");
    };
    assert_eq!(
        poll.api(),
        Package::new(Registry::Npm, "left-pad", &source.options).api()
    );
    assert_eq!(
        poll.remembered(),
        source.options.reading(Registry::Npm).remembered
    );
}

#[test]
fn a_registry_source_names_its_package_s_project() {
    assert_eq!(
        DockerHubKind::checked(named("library/nginx", None))
            .unwrap()
            .projects(),
        ["nginx"]
    );
    assert_eq!(
        PackagistKind::checked(named("vendor/name", None))
            .unwrap()
            .projects(),
        ["vendor/name"]
    );
}

#[test]
fn a_namespace_source_is_polled_as_its_packages_and_names_no_project() {
    let scope = |token: Option<&str>, visibility: Option<Declared>| RegistryOptions {
        package: None,
        scope: Some("@acme".to_owned()),
        visibility,
        ..options(token)
    };
    let source = NpmKind::checked(scope(None, None)).unwrap();
    assert_eq!(source.projects(), Vec::<String>::new());
    assert!(!source.unlisted());
    let herald_kinds::Polling::Many(expand) = source.poller(None, false) else {
        panic!("a namespace is polled as its packages");
    };
    assert_eq!(expand.api(), "https://registry.npmjs.org");
    assert!(
        NpmKind::checked(scope(Some("NPM_TOKEN"), None))
            .unwrap()
            .unlisted()
    );
    assert!(
        !NpmKind::checked(scope(Some("NPM_TOKEN"), Some(Declared::Public)))
            .unwrap()
            .unlisted()
    );
    let hub = |token: Option<&str>| RegistryOptions {
        package: None,
        namespace: Some("acme".to_owned()),
        username: token.map(|_| "acme".to_owned()),
        visibility: Some(Declared::Public),
        ..options(token)
    };
    assert!(!DockerHubKind::checked(hub(None)).unwrap().unlisted());
    assert!(DockerHubKind::checked(hub(Some("HUB"))).unwrap().unlisted());
    assert!(
        !NpmKind::checked(options(Some("NPM_TOKEN")))
            .unwrap()
            .unlisted()
    );
}

fn called(source: &RegistrySource, token: Option<&str>) -> Vec<(&'static str, String)> {
    let http = ScriptedHttp::new(Vec::new());
    let credential = token.map(|value| Credential::Named(Secret::new("REGISTRY_TOKEN", value)));
    match source.poller(credential, false) {
        herald_kinds::Polling::One(poll) => {
            let read = pollster::block_on(poll.polled(&http, None, jiff::Timestamp::UNIX_EPOCH));
            assert!(read.is_err());
        }
        herald_kinds::Polling::Many(expand) => {
            assert!(pollster::block_on(expand.listed(&http, None)).is_err());
        }
        _ => panic!("a registry source is polled as one or as its packages"),
    }
    http.called()
}

fn needed(permits: &'static [Permit], set: &[&str]) -> Vec<Permit> {
    let read = |key: &str| {
        set.contains(&key)
            .then(|| herald_kinds::Setting::Text("true".to_owned()))
    };
    permits
        .iter()
        .filter(|permit| permit.when.holds(&read))
        .copied()
        .collect()
}

fn undeclared_of<K: SourceKind<File = RegistryOptions, Options = RegistrySource>>(
    file: RegistryOptions,
    token: Option<&str>,
    set: &[&str],
) -> Vec<String> {
    let source = K::checked(file).unwrap();
    let permits = needed(K::PERMITS, set);
    let called = called(&source, token);
    assert_ne!(called.len(), 0, "{}", K::NAME);
    undeclared(&called, |method, path| declares(&permits, method, path))
}

#[test]
fn every_request_a_registry_source_makes_is_declared_where_its_config_needs_it() {
    let none = Vec::<String>::new();
    let owned = |key: &str, value: &str| {
        let mut file = RegistryOptions {
            package: None,
            ..options(None)
        };
        let value = Some(value.to_owned());
        match key {
            "scope" => file.scope = value,
            "vendor" => file.vendor = value,
            "owner" => file.owner = value,
            _ => file.namespace = value,
        }
        file
    };
    assert_eq!(
        undeclared_of::<CratesIoKind>(named("serde", None), None, &["package"]),
        none
    );
    assert_eq!(
        undeclared_of::<CratesIoKind>(owned("owner", "user:dtolnay"), None, &["owner"]),
        none
    );
    assert_eq!(
        undeclared_of::<NpmKind>(options(None), None, &["package"]),
        none
    );
    assert_eq!(
        undeclared_of::<NpmKind>(options(Some("NPM_TOKEN")), Some("t"), &["package", "token"]),
        none
    );
    assert_eq!(
        undeclared_of::<NpmKind>(owned("scope", "@acme"), None, &["scope"]),
        none
    );
    assert_eq!(
        undeclared_of::<PackagistKind>(named("vendor/name", None), None, &["package"]),
        none
    );
    assert_eq!(
        undeclared_of::<PackagistKind>(owned("vendor", "acme"), None, &["vendor"]),
        none
    );
    assert_eq!(
        undeclared_of::<DockerHubKind>(named("library/nginx", None), None, &["package"]),
        none
    );
    let hub = RegistryOptions {
        username: Some("someone".to_owned()),
        ..named("someone/app", Some("HUB_TOKEN"))
    };
    assert_eq!(
        undeclared_of::<DockerHubKind>(hub, Some("t"), &["package", "token"]),
        none
    );
    assert_eq!(
        undeclared_of::<DockerHubKind>(owned("namespace", "acme"), None, &["namespace"]),
        none
    );
}

#[test]
fn every_path_a_registry_source_declares_is_written_in_its_code() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let paths = [
        PackagistKind::PERMITS,
        CratesIoKind::PERMITS,
        NpmKind::PERMITS,
        DockerHubKind::PERMITS,
        crate::OciKind::PERMITS,
    ]
    .into_iter()
    .flatten()
    .flat_map(|permit| permit.calls)
    .map(|call| call.path);
    assert_eq!(unwritten(paths, &[&src]).unwrap(), Vec::<String>::new());
}

const SINCE: &str = "2026-01-02T00:00:00Z";

fn versions_of(registry: Registry, name: &str, pages: Option<usize>) -> Versions {
    let options = RegistryOptions {
        page: std::num::NonZeroUsize::new(1),
        pages: pages.and_then(std::num::NonZeroUsize::new),
        ..RegistryOptions::default()
    };
    Versions {
        package: Package::new(registry, name, &options),
        token: None,
        missing: Missing::Fail,
    }
}

fn marked() -> Cursor {
    Cursor {
        reached: std::collections::BTreeMap::from([(
            Signal::Package.name().to_owned(),
            SINCE.parse().unwrap(),
        )]),
        ..Cursor::default()
    }
}

fn polled_through(versions: &Versions, http: &ScriptedHttp, cursor: Option<&Cursor>) -> Polled {
    pollster::block_on(versions.polled(http, cursor, jiff::Timestamp::UNIX_EPOCH))
        .unwrap()
        .unwrap()
}

fn crate_page(num: &str, created: &str, seek: &str) -> Response {
    let body = serde_json::json!({
        "versions": [{ "num": num, "created_at": created, "yanked": false }],
        "meta": { "next_page": format!("?per_page=1&sort=date&seek={seek}") },
    });
    Response {
        status: 200,
        headers: Vec::new(),
        body: body.to_string().into_bytes(),
    }
}

fn identities(polled: &Polled) -> Vec<&str> {
    polled
        .events
        .iter()
        .map(|event| event.identity().as_str())
        .collect()
}

fn urls(http: &ScriptedHttp) -> Vec<String> {
    http.asked().into_iter().map(|(url, _)| url).collect()
}

const VERSIONS: &str = "https://crates.io/api/v1/crates/jiff/versions";

#[test]
fn crates_io_s_versions_are_read_back_by_their_next_page_announcing_each_newer_than_the_marker() {
    let http = ScriptedHttp::new(vec![
        crate_page("0.3.0", "2026-01-04T00:00:00Z", "a"),
        crate_page("0.2.9", "2026-01-03T00:00:00Z", "b"),
        crate_page("0.2.8", SINCE, "c"),
    ]);
    let polled = polled_through(
        &versions_of(Registry::CratesIo, "jiff", None),
        &http,
        Some(&marked()),
    );
    assert_eq!(
        urls(&http),
        [
            format!("{VERSIONS}?per_page=1&sort=date"),
            format!("{VERSIONS}?per_page=1&sort=date&seek=a"),
            format!("{VERSIONS}?per_page=1&sort=date&seek=b"),
        ]
    );
    assert_eq!(
        identities(&polled),
        ["crates-io/jiff/0.3.0", "crates-io/jiff/0.2.9"]
    );
    assert_eq!(
        polled.reached[Signal::Package.name()].to_string(),
        "2026-01-04T00:00:00Z"
    );
    assert!(!polled.cut);
}

#[test]
fn a_registry_read_back_to_its_most_pages_is_cut_and_one_without_a_marker_reads_one_page() {
    let script = || {
        vec![
            crate_page("0.3.0", "2026-01-04T00:00:00Z", "a"),
            crate_page("0.2.9", "2026-01-03T00:00:00Z", "b"),
        ]
    };
    let http = ScriptedHttp::new(script());
    let polled = polled_through(
        &versions_of(Registry::CratesIo, "jiff", Some(2)),
        &http,
        Some(&marked()),
    );
    assert_eq!(urls(&http).len(), 2);
    assert_eq!(
        identities(&polled),
        ["crates-io/jiff/0.3.0", "crates-io/jiff/0.2.9"]
    );
    assert!(polled.cut);
    let first = ScriptedHttp::new(script());
    let polled = polled_through(&versions_of(Registry::CratesIo, "jiff", None), &first, None);
    assert_eq!(urls(&first).len(), 1);
    assert_eq!(identities(&polled), ["crates-io/jiff/0.3.0"]);
    assert_eq!(
        polled.reached[Signal::Package.name()].to_string(),
        "2026-01-04T00:00:00Z"
    );
    assert!(!polled.cut);
}

#[test]
fn docker_hub_s_tags_follow_a_next_page_under_its_api_and_are_cut_at_one_elsewhere() {
    let tags = |name: &str, updated: &str, next: &str| {
        let body = serde_json::json!({
            "results": [{ "name": name, "last_updated": updated, "tag_last_pushed": updated }],
            "next": next,
        });
        Response {
            status: 200,
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        }
    };
    let second = "https://hub.docker.com/v2/namespaces/library/repositories/caddy/tags?page=2&page_size=1&ordering=last_updated";
    let http = ScriptedHttp::new(vec![
        tags("2.10", "2026-01-04T00:00:00Z", second),
        tags("2.9", SINCE, "https://hub.docker.com/v2/elsewhere"),
    ]);
    let caddy = versions_of(Registry::DockerHub, "caddy", None);
    let polled = polled_through(&caddy, &http, Some(&marked()));
    assert_eq!(
        urls(&http),
        [
            "https://hub.docker.com/v2/namespaces/library/repositories/caddy/tags?page_size=1&ordering=last_updated",
            second
        ]
    );
    assert_eq!(identities(&polled), ["docker.io/library/caddy/2.10"]);
    assert!(!polled.cut);
    let elsewhere = ScriptedHttp::new(vec![tags(
        "2.10",
        "2026-01-04T00:00:00Z",
        "https://elsewhere.example/v2/namespaces/library/repositories/caddy/tags?page=2",
    )]);
    let polled = polled_through(&caddy, &elsewhere, Some(&marked()));
    assert_eq!(urls(&elsewhere).len(), 1);
    assert!(polled.cut);
}

#[test]
fn a_package_answered_as_not_found_is_nothing_yet_where_its_source_waits_for_it() {
    let waiting = RegistryOptions {
        missing: Some(Missing::Wait),
        ..options(None)
    };
    let gone = || {
        ScriptedHttp::new(vec![herald_ports::Response {
            status: 404,
            headers: Vec::new(),
            body: b"{\"errors\":[]}".to_vec(),
        }])
    };
    let polled = |file: RegistryOptions| {
        let herald_kinds::Polling::One(poll) =
            CratesIoKind::checked(file).unwrap().poller(None, false)
        else {
            panic!("a package is polled as one");
        };
        let read = pollster::block_on(poll.polled(&gone(), None, jiff::Timestamp::UNIX_EPOCH));
        let awaited = pollster::block_on(poll.awaited(&gone()));
        (read, awaited)
    };
    let (read, awaited) = polled(waiting);
    let not_found = "the package was not found".to_owned();
    assert_eq!(read, Err(Unpolled::Missing(not_found.clone())));
    assert_eq!(awaited, Some(not_found));
    let (read, awaited) = polled(options(None));
    assert!(
        matches!(read, Err(Unpolled::Answered { status: 404, .. })),
        "{read:?}"
    );
    assert_eq!(awaited, None);
}

#[test]
fn a_registry_that_lists_no_dates_in_order_is_never_read_back() {
    let options = RegistryOptions::default();
    let page = crate_page("0.3.0", "2026-01-04T00:00:00Z", "a");
    for registry in [Registry::Npm, Registry::Packagist] {
        let package = Package::new(registry, "left-pad", &options);
        assert!(package.stamp().is_none());
        assert!(matches!(package.next(&page, None), Next::Ended));
    }
    let by_name = RegistryOptions {
        ordering: Some(crate::options::TagOrdering::Name),
        ..RegistryOptions::default()
    };
    assert!(
        Package::new(Registry::DockerHub, "caddy", &by_name)
            .stamp()
            .is_none()
    );
}

#[test]
fn a_crates_io_page_that_names_no_next_page_ends_the_read() {
    let last = Response {
        status: 200,
        headers: Vec::new(),
        body: serde_json::json!({
            "versions": [{ "num": "0.1.0", "created_at": SINCE, "yanked": false }],
            "meta": { "next_page": null },
        })
        .to_string()
        .into_bytes(),
    };
    let package = Package::new(Registry::CratesIo, "jiff", &RegistryOptions::default());
    assert!(matches!(package.next(&last, None), Next::Ended));
}

#[test]
fn a_package_answered_as_unchanged_polls_nothing() {
    let http = ScriptedHttp::new(vec![Response {
        status: 304,
        headers: Vec::new(),
        body: Vec::new(),
    }]);
    let versions = versions_of(Registry::CratesIo, "jiff", None);
    assert_eq!(
        pollster::block_on(versions.polled(&http, Some(&marked()), jiff::Timestamp::UNIX_EPOCH)),
        Ok(None)
    );
}
