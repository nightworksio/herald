use super::*;
use crate::packages::{Packaged, merged};

const SINCE: &str = "2026-01-02T00:00:00Z";

const READ: &str = "2026-01-01T23:59:59Z";

const NEWEST: &str = "2026-01-04T00:00:00Z";

fn marked() -> Cursor {
    Cursor {
        reached: BTreeMap::from([(Signal::Package.name().to_owned(), SINCE.parse().unwrap())]),
        ..polled_packages()
    }
}

fn linked(body: &Value, next: &str) -> Response {
    let link = format!("<{next}>; rel=\"next\"");
    answer(body, &[("Link", link.as_str())])
}

fn paged(pages: Option<usize>, chosen: SourceOptions) -> SourceOptions {
    SourceOptions {
        pages: pages.and_then(std::num::NonZeroUsize::new),
        ..chosen
    }
}

fn containers(pages: Option<usize>) -> SourceOptions {
    paged(
        pages,
        SourceOptions {
            package_types: Some(vec!["container".to_owned()]),
            ..SourceOptions::default()
        },
    )
}

const VERSIONS: &str =
    "https://api.github.com/orgs/O/packages/container/herald/versions?per_page=30";

#[test]
fn a_github_package_s_versions_are_read_back_by_their_link_until_a_page_holds_one_read_before() {
    let second = format!("{VERSIONS}&page=2");
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        ok(&json!([github_package("herald", Some(7))])),
        linked(&json!([container_version(&["v3"], NEWEST)]), &second),
        ok(&json!([container_version(&["v2"], SINCE)])),
    ]);
    let found = polled(
        &releases(Forge::GitHub, containers(None)),
        &http,
        Some(&marked()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(urls(&http)[2..], [VERSIONS.to_owned(), second]);
    assert_eq!(
        identities(&found),
        ["ghcr.io/o/herald/v3", "ghcr.io/o/herald/v2"]
    );
    assert_eq!(found.reached[Signal::Package.name()].to_string(), NEWEST);
    assert!(!found.cut);
}

#[test]
fn a_github_package_s_versions_read_back_to_the_most_pages_are_cut() {
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        ok(&json!([github_package("herald", Some(7))])),
        linked(
            &json!([container_version(&["v3"], NEWEST)]),
            &format!("{VERSIONS}&page=2"),
        ),
    ]);
    let found = polled(
        &releases(Forge::GitHub, containers(Some(1))),
        &http,
        Some(&marked()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(urls(&http).len(), 3);
    assert_eq!(identities(&found), ["ghcr.io/o/herald/v3"]);
    assert!(found.cut);
}

#[test]
fn a_gitlab_project_s_package_listing_is_read_back_by_its_link() {
    let first = "https://forge.example/api/projects/o%2Fr/packages?order_by=created_at&sort=desc&per_page=30&package_type=npm";
    let second = format!("{first}&page=2");
    let package = |version: &str, created: &str| json!({"id": 1, "name": "cli", "version": version, "package_type": "npm", "created_at": created});
    let http = ScriptedHttp::new(vec![
        gitlab_project(),
        linked(&json!([package("3.0.0", NEWEST)]), &second),
        ok(&json!([package("2.0.0", SINCE)])),
    ]);
    let chosen = SourceOptions {
        package_types: Some(vec!["npm".to_owned()]),
        ..SourceOptions::default()
    };
    let found = polled(
        &releases(Forge::GitLab, paged(None, chosen)),
        &http,
        Some(&marked()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        urls(&http),
        [
            "https://forge.example/api/projects/o%2Fr".to_owned(),
            first.to_owned(),
            second
        ]
    );
    assert_eq!(
        identities(&found),
        [
            "gitlab.example/npm/g/s/cli/3.0.0",
            "gitlab.example/npm/g/s/cli/2.0.0"
        ]
    );
    assert_eq!(found.reached[Signal::Package.name()].to_string(), NEWEST);
    assert!(!found.cut);
}

fn forgejo_repository() -> Response {
    ok(&json!({
        "id": 7,
        "name": "r",
        "full_name": "O/r", "html_url": "https://forge.example/O/r",
        "owner": {"login": "O"}
    }))
}

fn forgejo_version(version: &str, created: &str) -> Value {
    let mut listed = forgejo_package("npm", ("cli", version), Some(7));
    listed["created_at"] = json!(created);
    listed
}

#[test]
fn a_forgejo_owner_listing_reads_on_past_a_full_page_until_a_version_read_before_or_its_most_pages()
{
    let next = "https://forge.example/next";
    let one = |pages| {
        paged(
            pages,
            SourceOptions {
                page: std::num::NonZeroUsize::new(1),
                ..SourceOptions::default()
            },
        )
    };
    let http = ScriptedHttp::new(vec![
        forgejo_repository(),
        linked(
            &json!([forgejo_version("2.0.0", "2026-01-03T00:00:00Z")]),
            next,
        ),
        linked(
            &json!([forgejo_version("1.0.0", "2026-01-01T00:00:00Z")]),
            next,
        ),
    ]);
    let found = polled(&releases(Forge::Forgejo, one(None)), &http, Some(&marked()))
        .unwrap()
        .unwrap();
    assert_eq!(
        urls(&http)[1..],
        [
            "https://forge.example/api/packages/O?limit=50&page=1",
            "https://forge.example/api/packages/O?limit=50&page=2",
        ]
    );
    assert_eq!(identities(&found), ["forge.example/npm/O/cli/2.0.0"]);
    assert_eq!(
        found.unread,
        [Identity::new("forge.example/npm/O/cli/1.0.0")]
    );
    assert_eq!(
        found.reached[Signal::Package.name()].to_string(),
        "2026-01-03T00:00:00Z"
    );
    assert!(!found.cut);
    let cut = ScriptedHttp::new(vec![
        forgejo_repository(),
        linked(
            &json!([forgejo_version("2.0.0", "2026-01-03T00:00:00Z")]),
            next,
        ),
    ]);
    let found = polled(
        &releases(Forge::Forgejo, one(Some(1))),
        &cut,
        Some(&marked()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(urls(&cut).len(), 2);
    assert!(found.cut);
    let unmarked = ScriptedHttp::new(vec![
        forgejo_repository(),
        linked(
            &json!([forgejo_version("2.0.0", "2026-01-03T00:00:00Z")]),
            next,
        ),
    ]);
    polled(
        &releases(Forge::Forgejo, one(None)),
        &unmarked,
        Some(&polled_packages()),
    )
    .unwrap();
    assert_eq!(urls(&unmarked).len(), 2);
}

#[test]
fn a_forgejo_version_published_at_the_marker_reads_on_and_is_announced() {
    let next = "https://forge.example/next";
    let http = ScriptedHttp::new(vec![
        forgejo_repository(),
        linked(
            &json!([forgejo_version("2.0.0", "2026-01-03T00:00:00Z")]),
            next,
        ),
        linked(&json!([forgejo_version("1.5.0", SINCE)]), next),
        linked(&json!([forgejo_version("1.0.0", READ)]), next),
    ]);
    let chosen = paged(
        None,
        SourceOptions {
            page: std::num::NonZeroUsize::new(1),
            ..SourceOptions::default()
        },
    );
    let found = polled(&releases(Forge::Forgejo, chosen), &http, Some(&marked()))
        .unwrap()
        .unwrap();
    assert_eq!(
        urls(&http)[1..],
        [
            "https://forge.example/api/packages/O?limit=50&page=1",
            "https://forge.example/api/packages/O?limit=50&page=2",
            "https://forge.example/api/packages/O?limit=50&page=3",
        ]
    );
    assert_eq!(
        identities(&found),
        [
            "forge.example/npm/O/cli/2.0.0",
            "forge.example/npm/O/cli/1.5.0"
        ]
    );
    assert_eq!(
        found.unread,
        [Identity::new("forge.example/npm/O/cli/1.0.0")]
    );
}

fn one_a_page(chosen: SourceOptions) -> SourceOptions {
    SourceOptions {
        page: std::num::NonZeroUsize::new(1),
        ..chosen
    }
}

#[test]
fn a_full_page_of_a_github_package_s_versions_with_no_link_is_read_back_by_its_number() {
    let first = "https://api.github.com/orgs/O/packages/container/herald/versions?per_page=1";
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        ok(&json!([github_package("herald", Some(7))])),
        ok(&json!([container_version(&["v3"], NEWEST)])),
        ok(&json!([container_version(&["v2"], READ)])),
    ]);
    let found = polled(
        &releases(Forge::GitHub, one_a_page(containers(None))),
        &http,
        Some(&marked()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        urls(&http)[2..],
        [first.to_owned(), format!("{first}&page=2")]
    );
    assert_eq!(identities(&found), ["ghcr.io/o/herald/v3"]);
    assert!(!found.cut);
}

#[test]
fn a_full_page_of_a_gitlab_project_s_packages_with_no_link_is_read_back_by_its_number() {
    let first = "https://forge.example/api/projects/o%2Fr/packages?order_by=created_at&sort=desc&per_page=1&package_type=npm";
    let package = |version: &str, created: &str| json!({"id": 1, "name": "cli", "version": version, "package_type": "npm", "created_at": created});
    let http = ScriptedHttp::new(vec![
        gitlab_project(),
        ok(&json!([package("3.0.0", NEWEST)])),
        ok(&json!([package("2.0.0", READ)])),
    ]);
    let chosen = SourceOptions {
        package_types: Some(vec!["npm".to_owned()]),
        ..SourceOptions::default()
    };
    let found = polled(
        &releases(Forge::GitLab, one_a_page(chosen)),
        &http,
        Some(&marked()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        urls(&http)[1..],
        [first.to_owned(), format!("{first}&page=2")]
    );
    assert_eq!(identities(&found), ["gitlab.example/npm/g/s/cli/3.0.0"]);
    assert!(!found.cut);
}

#[test]
fn a_gitlab_project_s_package_listing_read_back_to_its_most_pages_is_cut() {
    let first = "https://forge.example/api/projects/o%2Fr/packages?order_by=created_at&sort=desc&per_page=30&package_type=npm";
    let package = json!({"id": 1, "name": "cli", "version": "3.0.0", "package_type": "npm", "created_at": NEWEST});
    let http = ScriptedHttp::new(vec![
        gitlab_project(),
        linked(&json!([package]), &format!("{first}&page=2")),
    ]);
    let chosen = SourceOptions {
        package_types: Some(vec!["npm".to_owned()]),
        ..SourceOptions::default()
    };
    let found = polled(
        &releases(Forge::GitLab, paged(Some(1), chosen)),
        &http,
        Some(&marked()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(urls(&http).len(), 2);
    assert!(found.cut);
}

#[test]
fn a_poll_that_reads_no_packages_keeps_how_far_the_poll_before_reached() {
    let cursor = marked();
    let kept = Packaged::kept(Some(&cursor));
    assert_eq!(kept.reached, Some(SINCE.parse().unwrap()));
    let releases = Cursor {
        reached: BTreeMap::from([("release".to_owned(), SINCE.parse().unwrap())]),
        ..Cursor::default()
    };
    let changed = Packaged {
        changed: true,
        ..Packaged::default()
    };
    let merged = merged(None, changed, Some(&releases)).unwrap();
    assert_eq!(merged.reached, releases.reached);
}

#[test]
fn an_owner_s_listing_that_names_a_next_page_outside_the_api_is_refused_and_never_followed() {
    let elsewhere = [("Link", "<https://evil.example/p2>; rel=\"next\"")];
    let http = ScriptedHttp::new(vec![
        github_repository("User"),
        answer(&json!([github_package("herald", Some(7))]), &elsewhere),
    ]);
    assert_eq!(
        polled(&releases(Forge::GitHub, containers(None)), &http, None),
        Err(Unpolled::Unreadable(
            "GitHub's packages could not be read: the listing's next page is outside the API it was asked of".to_owned()
        ))
    );
    assert_eq!(http.requests().len(), 2);
}

#[test]
fn a_rate_limited_package_listing_stops_the_poll_as_one() {
    let http = ScriptedHttp::new(vec![
        github_repository("Organization"),
        Response::new(429, Headers::new(), Vec::new()),
    ]);
    let chosen = SourceOptions {
        package_types: Some(vec!["container".to_owned()]),
        ..SourceOptions::default()
    };
    assert!(matches!(
        polled(&releases(Forge::GitHub, chosen), &http, None),
        Err(Unpolled::RateLimited(reason)) if reason.contains("GitHub's packages")
    ));
}

#[test]
fn a_package_version_its_forge_gives_no_time_of_polls_nothing() {
    let mut undated = container_version(&["v1"], NEWEST);
    undated["created_at"] = Value::Null;
    let http = ScriptedHttp::new(vec![
        github_repository("User"),
        ok(&json!([github_package("herald", Some(7))])),
        ok(&json!([undated])),
    ]);
    assert_eq!(
        polled(&releases(Forge::GitHub, containers(None)), &http, None),
        Err(Unpolled::Unreadable(
            "GitHub's package versions name no time herald was published".to_owned()
        ))
    );
}

#[test]
fn a_listing_of_packages_its_forge_shows_none_of_is_the_404_it_was_answered_with() {
    let gone = || Response::new(404, Headers::new(), b"{}".to_vec());
    let listed = || ok(&json!([github_package("herald", Some(7))]));
    let image = || {
        ok(
            &json!([{"path": "g/s/r", "location": "registry.gitlab.example/g/s/r", "id": 3, "name": ""}]),
        )
    };
    let of = |kind: &str| SourceOptions {
        package_types: Some(vec![kind.to_owned()]),
        ..SourceOptions::default()
    };
    for (forge, kind, answers, what) in [
        (
            Forge::GitHub,
            "container",
            vec![github_repository("User"), gone()],
            "GitHub's packages",
        ),
        (
            Forge::GitHub,
            "container",
            vec![github_repository("User"), listed(), gone()],
            "GitHub's package versions",
        ),
        (
            Forge::GitLab,
            "npm",
            vec![gitlab_project(), gone()],
            "GitLab's packages",
        ),
        (
            Forge::GitLab,
            "container",
            vec![gitlab_project(), gone()],
            "GitLab's container images",
        ),
        (
            Forge::GitLab,
            "container",
            vec![gitlab_project(), image(), gone()],
            "GitLab's image tags",
        ),
    ] {
        let refused = polled(
            &releases(forge, of(kind)),
            &ScriptedHttp::new(answers),
            None,
        );
        assert!(
            matches!(&refused, Err(Unpolled::Answered { status: 404, reason }) if reason.starts_with(what)),
            "{what}: {refused:?}"
        );
    }
}

#[test]
fn a_gitlab_package_listing_that_failed_and_a_github_package_with_no_page_poll_nothing() {
    let failed = ScriptedHttp::new(vec![
        gitlab_project(),
        Response::new(500, Headers::new(), b"{}".to_vec()),
    ]);
    let npm = SourceOptions {
        package_types: Some(vec!["npm".to_owned()]),
        ..SourceOptions::default()
    };
    let refused = polled(&releases(Forge::GitLab, npm), &failed, None);
    assert!(
        matches!(refused, Err(Unpolled::Answered { status: 500, .. })),
        "{refused:?}"
    );
    let mut unpaged = github_package("herald", Some(7));
    unpaged["html_url"] = Value::Null;
    let http = ScriptedHttp::new(vec![github_repository("User"), ok(&json!([unpaged]))]);
    assert_eq!(
        polled(&releases(Forge::GitHub, containers(None)), &http, None),
        Err(Unpolled::Unreadable(
            "GitHub's packages names no web page".to_owned()
        ))
    );
}
