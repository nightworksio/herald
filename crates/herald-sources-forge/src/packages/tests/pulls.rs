//! Images a source names, read through the registry with an anonymous
//! pull token.

use super::*;

const CHALLENGE: &str =
    r#"Bearer realm="https://ghcr.io/token",service="ghcr.io",scope="repository:o/app:pull""#;

fn challenged() -> Response {
    Response {
        status: 401,
        headers: vec![("WWW-Authenticate".to_owned(), CHALLENGE.to_owned())],
        body: Vec::new(),
    }
}

fn anonymous() -> Response {
    ok(&json!({"token": "anon"}))
}

fn tags(tags: &[&str]) -> Response {
    ok(&json!({"name": "o/app", "tags": tags}))
}

fn created(at: &str) -> Response {
    ok(&json!({"annotations": {"org.opencontainers.image.created": at}}))
}

fn pulled() -> SourceOptions {
    SourceOptions {
        packages: vec!["app".to_owned()],
        packages_through: Some(crate::PackagesThrough::Registry),
        ..SourceOptions::default()
    }
}

#[test]
fn a_github_repository_reads_the_images_it_names_through_the_registry_with_no_credential() {
    let releases = releases(Forge::GitHub, pulled());
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        challenged(),
        anonymous(),
        tags(&["v1.0.0", "latest", "v1.1.0-rc.1"]),
        created("2026-01-02T00:00:00Z"),
        created("2026-01-01T00:00:00Z"),
    ]);
    let found = polled(&releases, &http, None).unwrap().unwrap();
    assert_eq!(
        identities(&found),
        ["ghcr.io/o/app/v1.1.0-rc.1", "ghcr.io/o/app/v1.0.0"]
    );
    let rc = &found.events[0];
    assert_eq!(rc.kind(), &Kind::PACKAGE_VERSION);
    assert_eq!(rc.project(), "r");
    assert_eq!(rc.title(), "app v1.1.0-rc.1");
    assert_eq!(rc.signal(), Some(Signal::Package));
    assert!(rc.prerelease());
    assert_eq!(rc.attribute(herald_core::PACKAGE), Some(&text("app")));
    assert_eq!(
        rc.attribute(herald_core::PACKAGE_TYPE),
        Some(&text("container"))
    );
    assert_eq!(rc.link("release"), None);
    assert_eq!(
        urls(&http),
        [
            "https://api.github.com/repos/o/r",
            "https://ghcr.io/v2/o/app/tags/list?n=1000",
            "https://ghcr.io/token?service=ghcr.io&scope=repository%3Ao%2Fapp%3Apull",
            "https://ghcr.io/v2/o/app/tags/list?n=1000",
            "https://ghcr.io/v2/o/app/manifests/v1.1.0-rc.1",
            "https://ghcr.io/v2/o/app/manifests/v1.0.0",
        ]
    );
    assert!(
        http.requests()[1..]
            .iter()
            .all(|request| !request.headers.iter().any(|(name, value)| {
                name.eq_ignore_ascii_case("Authorization")
                    && !value.expose().starts_with("Bearer anon")
            }))
    );
    assert_eq!(
        found.signals.get(&Signal::Package),
        Some(&Validators::default())
    );
}

#[test]
fn a_tag_seen_before_is_remembered_unread_and_only_a_new_one_is_dated() {
    let releases = releases(Forge::GitHub, pulled());
    let cursor = Cursor {
        seen: vec![Identity::new("ghcr.io/o/app/v1.0.0")],
        ..polled_packages()
    };
    let http = ScriptedHttp::new(vec![
        github_repository("User"),
        challenged(),
        anonymous(),
        tags(&["v1.0.0", "v2.0.0"]),
        created("2026-02-01T00:00:00Z"),
    ]);
    let found = polled(&releases, &http, Some(&cursor)).unwrap().unwrap();
    assert_eq!(identities(&found), ["ghcr.io/o/app/v2.0.0"]);
    assert_eq!(found.unread, [Identity::new("ghcr.io/o/app/v1.0.0")]);
    assert_eq!(http.requests().len(), 5);
}

#[test]
fn an_image_the_registry_will_not_pull_anonymously_fails_the_poll_naming_the_api() {
    let releases = releases(Forge::GitHub, pulled());
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        challenged(),
        Response {
            status: 403,
            headers: Vec::new(),
            body: br#"{"errors":[{"code":"DENIED"}]}"#.to_vec(),
        },
    ]);
    assert_eq!(
        polled(&releases, &http, None).unwrap_err(),
        Unpolled::Unreadable(
            "the registry refuses o/app an anonymous pull, as it does an image that is not public or does not exist; read a private image with packages_through = \"api\" and a token that may read packages".to_owned()
        )
    );
}

#[test]
fn an_owner_no_image_path_begins_with_is_never_asked_for() {
    let releases = releases(Forge::GitHub, pulled());
    let http = ScriptedHttp::new(vec![ok(&json!({
        "id": 7,
        "name": "r",
        "html_url": "https://github.com/-o/r",
        "visibility": "public",
        "owner": {"login": "-o", "type": "User"}
    }))]);
    assert!(matches!(
        polled(&releases, &http, None),
        Err(Unpolled::Unreadable(reason)) if reason.contains("which no image's path begins with")
    ));
    assert_eq!(http.requests().len(), 1);
}

#[test]
fn a_source_reading_through_the_registry_reaches_its_hosts_beside_the_api() {
    let pulling = releases(Forge::GitHub, pulled());
    assert_eq!(
        herald_kinds::Poll::bases(&pulling),
        [
            "https://api.github.com",
            "https://ghcr.io",
            "https://pkg-containers.githubusercontent.com"
        ]
    );
    let listing = releases(Forge::GitHub, SourceOptions::default());
    assert!(herald_kinds::Poll::bases(&listing).is_empty());
}
