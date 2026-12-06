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
    assert!(first.events.is_empty());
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
        Err(Unpolled::Unreadable(format!(
            "npm has had no package sdk-ts since {}, past unpublished_window, 2d; check package, or raise unpublished_window",
            at(0)
        )))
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
    assert!(matches!(gone, Err(Unpolled::Unreadable(_))), "{gone:?}");
    let failing = NpmKind::checked(named("sdk-ts", None)).unwrap();
    assert_eq!(one(&failing).unpublished_window(), None);
    let refused = poll_at(&one(&failing), vec![reply(404, "{}")], None, at(0));
    assert!(
        matches!(refused, Err(Unpolled::Unreadable(_))),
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
    assert!(
        DockerHubKind::checked(hub(Some("HUB")))
            .unwrap()
            .notes()
            .is_empty()
    );
    assert!(
        NpmKind::checked(scope(None, None))
            .unwrap()
            .notes()
            .is_empty()
    );
    assert!(
        DockerHubKind::checked(named("library/caddy", None))
            .unwrap()
            .notes()
            .is_empty()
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
