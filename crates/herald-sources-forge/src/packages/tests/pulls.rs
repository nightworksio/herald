//! Images a source names, read through the registry: on ghcr.io with the
//! source's token where it has one, and with an anonymous pull token
//! otherwise.

use lunarlight_http::Headers;

use super::*;

const CHALLENGE: &str =
    r#"Bearer realm="https://ghcr.io/token",service="ghcr.io",scope="repository:o/app:pull""#;

fn challenged() -> Response {
    Response {
        most: usize::MAX,
        status: 401,
        headers: Headers::received([("WWW-Authenticate", CHALLENGE)]),
        body: Some(Vec::new()),
    }
}

fn anonymous() -> Response {
    ok(&json!({"token": "anon"}))
}

fn tags(tags: &[&str]) -> Response {
    ok(&json!({"name": "o/app", "tags": tags}))
}

fn created(at: &str) -> Response {
    ok(&json!({
        "annotations": {"org.opencontainers.image.created": at},
        "config": {
            "mediaType": "application/vnd.oci.image.config.v1+json",
            "digest": format!("sha256:{}", herald_core::digest("{}")),
            "size": 2
        }
    }))
}

fn pulled() -> SourceOptions {
    SourceOptions {
        packages: vec!["app".to_owned()],
        packages_through: Some(crate::PackagesThrough::Registry),
        ..SourceOptions::default()
    }
}

/// The whole URL of each request `http` was asked, a token service's among
/// them, each at a path the forges declare.
fn asked(http: &ScriptedHttp) -> Vec<String> {
    let urls: Vec<String> = http
        .requests()
        .iter()
        .map(|request| request.url.expose().to_string())
        .collect();
    assert_eq!(crate::declared::unknown(&urls), Vec::<String>::new());
    urls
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
    let round: jiff::Timestamp = "2026-01-03T00:00:00Z".parse().unwrap();
    let found = pollster::block_on(releases.polled(&http, None, round))
        .unwrap()
        .unwrap();
    assert_eq!(
        identities(&found),
        ["ghcr.io/o/app/v1.1.0-rc.1", "ghcr.io/o/app/v1.0.0"]
    );
    let rc = &found.events[0];
    assert_eq!(rc.occurred(), "2026-01-02T00:00:00Z".parse().unwrap());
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
        asked(&http),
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
        Response::new(
            403,
            Headers::new(),
            br#"{"errors":[{"code":"DENIED"}]}"#.to_vec(),
        ),
    ]);
    assert_eq!(
        polled(&releases, &http, None).unwrap_err(),
        Unpolled::Answered {
            status: 403,
            reason: "the registry refuses o/app an anonymous pull, as it does an image that is not public or does not exist; give token where it is a private image on ghcr.io, or read it with packages_through = \"api\" and a token that may read packages".to_owned()
        }
    );
}

#[test]
fn a_registry_failing_to_list_an_image_fails_the_poll_with_its_answer() {
    let releases = releases(Forge::GitHub, pulled());
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        challenged(),
        anonymous(),
        Response::new(500, Headers::new(), Vec::new()),
    ]);
    assert!(matches!(
        polled(&releases, &http, None),
        Err(Unpolled::Answered { status: 500, reason })
            if reason.starts_with("the registry's tags of a repository was answered with 500")
    ));
    assert_eq!(http.requests().len(), 4);
}

#[test]
fn an_image_listing_more_tags_than_most_tags_fails_the_poll() {
    let releases = releases(
        Forge::GitHub,
        SourceOptions {
            most_tags: std::num::NonZeroUsize::new(2),
            ..pulled()
        },
    );
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        challenged(),
        anonymous(),
        tags(&["v1.0.0", "latest", "v1.1.0-rc.1"]),
    ]);
    let failed = format!("{:?}", polled(&releases, &http, None));
    assert!(
        failed.contains("lists more than 2 tags, most_tags"),
        "{failed}"
    );
}

#[test]
fn a_source_pulling_images_from_a_forge_with_no_registry_named_finds_none_and_asks_no_registry() {
    let http = ScriptedHttp::new(vec![ok(&json!({
        "id": 7,
        "name": "r",
        "full_name": "O/r", "html_url": "https://forge.example/O/r",
        "owner": {"login": "O"}
    }))]);
    let found = polled(&releases(Forge::Forgejo, pulled()), &http, None)
        .unwrap()
        .unwrap();
    assert_eq!(identities(&found), [] as [&str; 0]);
    assert_eq!(found.unread, Vec::<Identity>::new());
    assert_eq!(http.requests().len(), 1);
}

fn with_job_token(releases: Releases) -> Releases {
    Releases {
        token: Some(crate::Token::Run(lunarlight_secret::Secret::named(
            "GITHUB_TOKEN",
            "job-token",
        ))),
        ..releases
    }
}

fn authorization(request: &lunarlight_http::Request) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("Authorization"))
        .map(|(_, value)| value.expose().to_string())
}

#[test]
fn a_source_with_a_token_takes_it_to_ghcr_s_token_service_as_basic_and_nowhere_else_there() {
    let releases = with_job_token(releases(Forge::GitHub, pulled()));
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        challenged(),
        ok(&json!({"token": "issued"})),
        tags(&["v1.0.0"]),
        created("2026-01-02T00:00:00Z"),
    ]);
    let found = polled(&releases, &http, None).unwrap().unwrap();
    assert_eq!(identities(&found), ["ghcr.io/o/app/v1.0.0"]);
    let requests = http.requests();
    assert_eq!(
        authorization(&requests[0]).as_deref(),
        Some("Bearer job-token")
    );
    assert_eq!(authorization(&requests[1]), None);
    assert_eq!(
        requests[2].url.expose().as_str(),
        "https://ghcr.io/token?service=ghcr.io&scope=repository%3Ao%2Fapp%3Apull"
    );
    assert_eq!(
        authorization(&requests[2]),
        Some(format!(
            "Basic {}",
            herald_core::basic("herald", "job-token")
        ))
    );
    assert_eq!(
        authorization(&requests[3]).as_deref(),
        Some("Bearer issued")
    );
    assert_eq!(
        authorization(&requests[4]).as_deref(),
        Some("Bearer issued")
    );
}

#[test]
fn a_token_ghcr_refuses_fails_the_poll_naming_what_may_read_the_image() {
    let releases = with_job_token(releases(Forge::GitHub, pulled()));
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        challenged(),
        Response::new(
            403,
            Headers::new(),
            br#"{"errors":[{"code":"DENIED"}]}"#.to_vec(),
        ),
    ]);
    assert_eq!(
        polled(&releases, &http, None).unwrap_err(),
        Unpolled::Answered {
            status: 403,
            reason: "ghcr.io refuses o/app a pull with the source's token, as it does an image the token may not read or that does not exist; give a token that may read it, such as a job's GITHUB_TOKEN with packages: read in a repository the package grants read access".to_owned()
        }
    );
}

#[test]
fn a_registry_other_than_ghcr_is_asked_with_no_credential_though_the_source_has_a_token() {
    let releases = with_job_token(releases(
        Forge::GitHub,
        SourceOptions {
            registry: Some("registry.example".to_owned()),
            ..pulled()
        },
    ));
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        Response {
            most: usize::MAX,
            status: 401,
            headers: Headers::received(vec![(
                "WWW-Authenticate".to_owned(),
                r#"Bearer realm="https://registry.example/token",service="registry.example""#
                    .to_owned(),
            )]),
            body: Some(Vec::new()),
        },
        anonymous(),
        tags(&["v1.0.0"]),
        created("2026-01-02T00:00:00Z"),
    ]);
    let found = polled(&releases, &http, None).unwrap().unwrap();
    assert_eq!(identities(&found), ["registry.example/o/app/v1.0.0"]);
    let requests = http.requests();
    assert_eq!(authorization(&requests[2]), None);
    assert!(
        requests[1..]
            .iter()
            .filter_map(authorization)
            .all(|authorization| authorization == "Bearer anon")
    );
}

#[test]
fn an_owner_no_image_path_begins_with_is_never_asked_for() {
    let releases = releases(Forge::GitHub, pulled());
    let http = ScriptedHttp::new(vec![ok(&json!({
        "id": 7,
        "name": "r",
        "full_name": "-o/r", "html_url": "https://github.com/-o/r",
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
    assert_eq!(herald_kinds::Poll::bases(&listing), [] as [String; 0]);
}

#[test]
fn an_image_whose_manifest_names_no_time_is_dated_by_its_config() {
    let releases = releases(Forge::GitHub, pulled());
    let config = r#"{"created":"2025-12-31T00:00:00Z"}"#;
    let digest = format!("sha256:{}", herald_core::digest(config));
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        tags(&["v1.0.0"]),
        ok(&json!({"config": {
            "mediaType": "application/vnd.oci.image.config.v1+json",
            "digest": digest,
            "size": config.len()
        }})),
        Response::new(200, Headers::new(), config.as_bytes().to_vec()),
    ]);
    let round: jiff::Timestamp = "2026-01-03T00:00:00Z".parse().unwrap();
    let found = pollster::block_on(releases.polled(&http, None, round))
        .unwrap()
        .unwrap();
    assert_eq!(
        found.events[0].occurred(),
        "2025-12-31T00:00:00Z".parse().unwrap()
    );
    assert_eq!(
        asked(&http)[3],
        format!("https://ghcr.io/v2/o/app/blobs/{digest}")
    );
}
