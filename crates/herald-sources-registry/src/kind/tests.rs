use herald_kinds::{Credential, Fault, Permit, Probed, SourceConfig, SourceKind, declares};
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
            DockerHubKind::NAME,
            PyPiKind::NAME
        ],
        ["packagist", "crates-io", "npm", "docker-hub", "pypi"]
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
        (
            PyPiKind::checked(named("python-dateutil", None)),
            Registry::PyPi,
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

fn waiting(window: Option<&str>) -> RegistrySource {
    NpmKind::checked(RegistryOptions {
        unpublished: Some(crate::Unpublished::Wait),
        unpublished_window: window.and_then(herald_core::Duration::parse),
        ..named("sdk-ts", None)
    })
    .unwrap()
}

fn one(source: &RegistrySource) -> Arc<dyn Poll> {
    let herald_kinds::Polling::One(poll) = source.poller(None, false) else {
        panic!("a source of one is polled as one");
    };
    poll
}

fn reply(status: u16, body: &str) -> herald_ports::Response {
    herald_ports::Response {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    }
}

const PUBLISHED: &str = r#"{"versions": {"0.1.0": {}}, "time": {"0.1.0": "2026-12-06T09:00:00Z"}}"#;

fn at(seconds: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(1_800_000_000 + seconds).unwrap()
}

fn poll_at(
    poll: &Arc<dyn Poll>,
    answers: Vec<herald_ports::Response>,
    cursor: Option<&Cursor>,
    now: jiff::Timestamp,
) -> Result<Option<Polled>, Unpolled> {
    pollster::block_on(poll.polled(&ScriptedHttp::new(answers), cursor, now))
}

#[test]
fn a_waiting_source_finds_nothing_while_its_package_is_missing_then_announces_its_first_versions() {
    let poll = one(&waiting(Some("2d")));
    assert_eq!(
        poll.unpublished_window(),
        Some(SignedDuration::from_hours(48))
    );
    let first = poll_at(&poll, vec![reply(404, "{}")], None, at(0))
        .unwrap()
        .unwrap();
    assert_eq!(first.unpublished, Some(at(0)));
    assert_eq!(first.events, Vec::new());
    let cursor = Cursor::default().advanced(&first, 500);
    let later = poll_at(&poll, vec![reply(404, "{}")], Some(&cursor), at(86_400))
        .unwrap()
        .unwrap();
    assert_eq!(later.unpublished, Some(at(0)));
    let published = poll_at(
        &poll,
        vec![reply(200, PUBLISHED)],
        Some(&cursor),
        at(90_000),
    )
    .unwrap()
    .unwrap();
    assert_eq!(published.unpublished, None);
    assert_eq!(published.events[0].identity().as_str(), "npm/sdk-ts/0.1.0");
    assert_eq!(
        poll_at(&poll, vec![reply(404, "{}")], Some(&cursor), at(172_801)),
        Err(Unpolled::Answered {
            status: 404,
            reason: format!(
                "npm has had no package sdk-ts since {}, past unpublished_window, 2d; check package, or raise unpublished_window",
                at(0)
            )
        })
    );
    assert_eq!(
        poll_at(&poll, vec![reply(304, "")], Some(&cursor), at(1)),
        Ok(None)
    );
}

#[test]
fn a_package_seen_before_or_a_source_that_does_not_wait_fails_on_a_missing_package() {
    let seen = Cursor {
        seen: vec![herald_core::Identity::new("npm/sdk-ts/0.1.0")],
        ..Cursor::default()
    };
    let gone = poll_at(
        &one(&waiting(None)),
        vec![reply(404, "{}")],
        Some(&seen),
        at(0),
    );
    assert!(
        matches!(gone, Err(Unpolled::Answered { status: 404, .. })),
        "{gone:?}"
    );
    let failing = NpmKind::checked(named("sdk-ts", None)).unwrap();
    assert_eq!(one(&failing).unpublished_window(), None);
    let refused = poll_at(&one(&failing), vec![reply(404, "{}")], None, at(0));
    assert!(
        matches!(refused, Err(Unpolled::Answered { status: 404, .. })),
        "{refused:?}"
    );
}

fn probed(source: &RegistrySource, answers: Vec<herald_ports::Response>) -> Vec<Probed> {
    pollster::block_on(one(source).probed(&ScriptedHttp::new(answers)))
}

#[test]
fn doctor_reads_a_package_s_versions_and_tells_a_missing_one_by_whether_its_source_waits() {
    let failing = NpmKind::checked(named("sdk-ts", None)).unwrap();
    assert_eq!(probed(&failing, vec![reply(200, PUBLISHED)]), []);
    assert_eq!(
        probed(&failing, vec![reply(404, "{}")]),
        [Probed::gap(
            "package",
            "npm has no package sdk-ts; check package, or set unpublished = \"wait\" where its first version is still to come"
        )]
    );
    assert_eq!(
        probed(&waiting(None), vec![reply(404, "{}")]),
        [Probed::note(
            "unpublished",
            "npm has no package sdk-ts yet; the source waits for its first version up to 30d from the poll that first finds it missing"
        )]
    );
    let unread = probed(&failing, vec![reply(500, "")]);
    assert_eq!(unread.len(), 1);
    assert_eq!(unread[0].key, "package");
    assert!(!unread[0].note);
    let unreachable = probed(&failing, Vec::new());
    assert_eq!(unreachable.len(), 1);
    assert_eq!(unreachable[0].key, "package");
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
    assert_eq!(
        DockerHubKind::checked(hub(None)).unwrap().notes(),
        [docker_hub::ANONYMOUS_NOTE]
    );
    assert!(
        docker_hub::ANONYMOUS_NOTE.contains(&format!("at most {} ", docker_hub::ANONYMOUS_LISTED))
    );
    assert_eq!(
        DockerHubKind::checked(hub(Some("HUB"))).unwrap().notes(),
        Vec::<&str>::new()
    );
    assert_eq!(
        NpmKind::checked(scope(None, None)).unwrap().notes(),
        Vec::<&str>::new()
    );
    assert_eq!(
        DockerHubKind::checked(named("library/caddy", None))
            .unwrap()
            .notes(),
        Vec::<&str>::new()
    );
    assert!(
        NpmKind::checked(options(Some("NPM_TOKEN")))
            .unwrap()
            .unlisted()
    );
    assert!(
        !NpmKind::checked(RegistryOptions {
            visibility: Some(Declared::Public),
            ..options(Some("NPM_TOKEN"))
        })
        .unwrap()
        .unlisted()
    );
    assert!(!NpmKind::checked(options(None)).unwrap().unlisted());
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
fn every_path_a_registry_source_declares_is_written_in_its_code_or_the_wire_it_reads_with() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = manifest.join("src");
    let wire = manifest.join("../herald-wire/src");
    let paths = [
        PackagistKind::PERMITS,
        CratesIoKind::PERMITS,
        NpmKind::PERMITS,
        DockerHubKind::PERMITS,
        PyPiKind::PERMITS,
        crate::OciKind::PERMITS,
    ]
    .into_iter()
    .flatten()
    .flat_map(|permit| permit.calls)
    .map(|call| call.path);
    assert_eq!(
        unwritten(paths, &[&src, &wire]).unwrap(),
        Vec::<String>::new()
    );
}

const SINCE: &str = "2026-01-02T00:00:00Z";

const READ: &str = "2026-01-01T23:59:59Z";

fn versions_of(registry: Registry, name: &str, pages: Option<usize>) -> Versions {
    let options = RegistryOptions {
        page: std::num::NonZeroUsize::new(1),
        pages: pages.and_then(std::num::NonZeroUsize::new),
        ..RegistryOptions::default()
    };
    Versions {
        package: Package::new(registry, name, &options),
        token: None,
        waits: None,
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
fn a_crates_io_version_published_at_the_marker_reads_on_and_is_announced() {
    let http = ScriptedHttp::new(vec![
        crate_page("0.3.0", "2026-01-04T00:00:00Z", "a"),
        crate_page("0.2.9", SINCE, "b"),
        crate_page("0.2.8", READ, "c"),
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
    assert!(polled.events.iter().all(herald_core::Event::fixed_time));
}

#[test]
fn crates_io_s_versions_are_read_back_by_their_next_page_announcing_each_newer_than_the_marker() {
    let http = ScriptedHttp::new(vec![
        crate_page("0.3.0", "2026-01-04T00:00:00Z", "a"),
        crate_page("0.2.9", "2026-01-03T00:00:00Z", "b"),
        crate_page("0.2.8", READ, "c"),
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
        tags("2.9", READ, "https://hub.docker.com/v2/elsewhere"),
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
    assert!(!polled.events.iter().any(herald_core::Event::fixed_time));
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

#[test]
fn a_package_answered_as_not_found_fails_the_poll_with_its_status() {
    let http = ScriptedHttp::new(vec![Response {
        status: 404,
        headers: Vec::new(),
        body: b"{\"errors\":[]}".to_vec(),
    }]);
    let versions = versions_of(Registry::CratesIo, "jiff", None);
    let read = pollster::block_on(versions.polled(&http, None, jiff::Timestamp::UNIX_EPOCH));
    assert!(
        matches!(read, Err(Unpolled::Answered { status: 404, .. })),
        "{read:?}"
    );
}

#[test]
fn a_docker_hub_cursor_is_fitted_to_a_small_store_and_another_registry_s_is_left() {
    let hub = DockerHubKind::checked(RegistryOptions {
        pages: std::num::NonZeroUsize::new(16),
        page: std::num::NonZeroUsize::new(100),
        ..named("library/caddy", None)
    })
    .unwrap();
    let remembers = hub.remembers(0).unwrap();
    assert_eq!(remembers.identities, 1600);
    assert_eq!(remembers.each, "docker.io".len() + 1 + 255 + 1 + 133);
    assert_eq!(remembers.besides, &[] as &[&str]);
    assert!(hub.fitted(48_000, 0).is_none());
    let remembering = DockerHubKind::checked(RegistryOptions {
        remembered: std::num::NonZeroUsize::new(500),
        ..named("library/caddy", None)
    })
    .unwrap();
    assert!(remembering.fitted(1_000_000, 0).is_none());
    let unnamed = DockerHubKind::checked(named("library/caddy", None)).unwrap();
    assert_eq!(unnamed.remembers(0).unwrap().besides, ["pages", "page"]);
    let fitted = unnamed.fitted(48_000, 0).unwrap();
    let fitted = fitted.of::<RegistrySource>().unwrap();
    let fitting = (48_000 - 4096) / ("docker.io".len() + 1 + 255 + 1 + 133);
    assert_eq!(
        fitted.options.remembered,
        std::num::NonZeroUsize::new(fitting)
    );
    assert_eq!(fitted.fitted, Some(&["pages"][..]));
    assert_eq!(fitted.options.pages, std::num::NonZeroUsize::new(1));
    let each = "docker.io".len() + 1 + 255 + 1 + 133;
    let small = unnamed.fitted(4096 + 5 * each, 0).unwrap();
    let small = small.of::<RegistrySource>().unwrap();
    assert_eq!(
        (small.options.pages, small.options.page, small.fitted),
        (
            std::num::NonZeroUsize::new(1),
            std::num::NonZeroUsize::new(5),
            Some(&["pages", "page"][..])
        )
    );
    assert_eq!(
        fitted.remembers(0).map(|remembers| remembers.bound),
        Some(herald_kinds::Bound::Fitted)
    );
    assert_eq!(
        CratesIoKind::checked(options(None)).unwrap().remembers(0),
        None
    );
}
