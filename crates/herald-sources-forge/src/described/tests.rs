use std::collections::BTreeMap;

use herald_core::itself::unversioned;
use herald_ports::Asking;
use herald_testing::ScriptedHttp;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use proptest::prelude::*;
use serde_json::{Value, json};

use super::*;
use crate::SourceOptions;

const ETAG: &str = "W/\"abc\"";
const MODIFIED: &str = "Sat, 31 Oct 2026 05:17:30 GMT";

/// What each forge sent of a repository and its releases.
const SENT: [(Forge, &str, &str, &str); 3] = [
    (
        Forge::GitHub,
        "neovim/neovim",
        include_str!("../../fixtures/github/repository.json"),
        include_str!("../../fixtures/github/releases.json"),
    ),
    (
        Forge::GitLab,
        "gitlab-org/cli",
        include_str!("../../fixtures/gitlab/project.json"),
        include_str!("../../fixtures/gitlab/releases.json"),
    ),
    (
        Forge::Forgejo,
        "forgejo/forgejo",
        include_str!("../../fixtures/forgejo/repository.json"),
        include_str!("../../fixtures/forgejo/releases.json"),
    ),
];

fn answer(status: u16, body: &str) -> Response {
    Response {
        most: usize::MAX,
        status,
        headers: Headers::received(vec![
            ("ETag".to_owned(), ETAG.to_owned()),
            ("Last-Modified".to_owned(), MODIFIED.to_owned()),
        ]),
        body: Some(body.as_bytes().to_vec()),
    }
}

fn origin(forge: Forge, path: &str, api: Option<&str>) -> Origin {
    let options = SourceOptions {
        api: api.map(ToOwned::to_owned),
        ..SourceOptions::default()
    };
    Origin::new(forge, &options, path)
}

fn described(forge: Forge, path: &str, answer: Response) -> Result<Described, Unpolled> {
    let http = ScriptedHttp::new(vec![answer]);
    pollster::block_on(origin(forge, path, None).described(&http as &dyn DynHttp, None))
}

fn released(forge: Forge, path: &str, answer: Response) -> Result<Released, Unpolled> {
    let http = ScriptedHttp::new(vec![answer]);
    pollster::block_on(origin(forge, path, None).releases(&http as &dyn DynHttp, None, None))
}

fn tagged(forge: Forge, path: &str, tag: &str, answer: Response) -> Result<Release, Unpolled> {
    let http = ScriptedHttp::new(vec![answer]);
    pollster::block_on(origin(forge, path, None).release(&http as &dyn DynHttp, (tag, None)))
}

fn polled(
    (forge, path, repository, _): (Forge, &str, &str, &str),
    releases: &Value,
) -> Result<Polled, String> {
    let repository = described(forge, path, answer(200, repository))
        .unwrap()
        .repository;
    released(forge, path, answer(200, &releases.to_string()))
        .unwrap()
        .polled(forge, &repository, PrereleaseRule::default())
        .map_err(|error| error.to_string())
}

#[test]
fn each_forge_s_repository_is_named_as_its_events_name_it() {
    let found: Vec<(u64, String, Option<String>, String, String, bool)> = SENT
        .into_iter()
        .map(|(forge, path, sent, _)| {
            let read = described(forge, path, answer(200, sent)).unwrap();
            assert_eq!(read.origin.id, read.repository.id.to_string());
            assert_eq!(read.origin.visibility, Visibility::Public);
            assert_eq!(read.origin.repository, path);
            let organization = read.of_an_organization();
            (
                read.repository.id,
                read.repository.name,
                read.repository.page,
                read.origin.host,
                read.origin.owner,
                organization,
            )
        })
        .collect();
    let named = |id: u64, name: &str, page: &str, host: &str, owner: &str, organization| {
        (
            id,
            name.to_owned(),
            Some(page.to_owned()),
            host.to_owned(),
            owner.to_owned(),
            organization,
        )
    };
    assert_eq!(
        found,
        [
            named(
                16_408_992,
                "neovim",
                "https://github.com/neovim/neovim",
                "github.com",
                "neovim",
                true
            ),
            named(
                34_675_721,
                "cli",
                "https://gitlab.com/gitlab-org/cli",
                "gitlab.com",
                "gitlab-org",
                true
            ),
            named(
                73_144,
                "forgejo",
                "https://codeberg.org/forgejo/forgejo",
                "codeberg.org",
                "forgejo",
                false
            ),
        ]
    );
}

#[test]
fn a_gitlab_project_is_named_by_its_name_and_not_its_path() {
    let mut project: Value = serde_json::from_str(SENT[1].2).unwrap();
    project["name"] = json!("GitLab CLI");
    project["visibility"] = json!("internal");
    let read = described(
        Forge::GitLab,
        "gitlab-org/cli",
        answer(200, &project.to_string()),
    )
    .unwrap();
    assert_eq!(read.repository.name, "GitLab CLI");
    assert_eq!(read.origin.visibility, Visibility::Internal);
    project["visibility"] = json!("private");
    let read = described(
        Forge::GitLab,
        "gitlab-org/cli",
        answer(200, &project.to_string()),
    )
    .unwrap();
    assert_eq!(read.origin.visibility, Visibility::Private);
}

#[test]
fn a_repository_the_api_answers_with_is_the_origin_of_its_events() {
    let read = |forge, path, sent: &Value| {
        described(forge, path, answer(200, &sent.to_string())).map(|read| read.origin)
    };
    let mut github = json!({
        "id": 7, "name": "herald", "full_name": "lemonfiber/herald",
        "html_url": "https://github.com/lemonfiber/herald", "topics": ["media"],
        "custom_properties": {"team": "media", "tier": ["core", "edge"], "unset": null},
        "visibility": "internal"
    });
    assert_eq!(
        read(Forge::GitHub, "x/y", &github),
        Ok(herald_core::Origin {
            forge: "github".to_owned(),
            host: "github.com".to_owned(),
            owner: "lemonfiber".to_owned(),
            repository: "lemonfiber/herald".to_owned(),
            id: "7".to_owned(),
            topics: vec!["media".to_owned()],
            properties: BTreeMap::from([
                ("team".to_owned(), vec!["media".to_owned()]),
                (
                    "tier".to_owned(),
                    vec!["core".to_owned(), "edge".to_owned()]
                ),
            ]),
            visibility: Visibility::Internal,
            areas: None,
            source: None,
        })
    );
    github["visibility"] = json!(null);
    let silent = read(Forge::GitHub, "x/y", &github).unwrap();
    assert_eq!(silent.visibility, Visibility::Private);
    github["topics"] = json!(3);
    assert!(read(Forge::GitHub, "x/y", &github).is_err());
    let forgejo = json!({
        "id": 8, "name": "gate", "full_name": "nightworks/gate",
        "html_url": "https://codeberg.org/nightworks/gate", "private": false, "internal": true
    });
    let origin = read(Forge::Forgejo, "nightworks/gate", &forgejo).unwrap();
    assert_eq!(origin.visibility, Visibility::Internal);
    assert!(origin.topics.is_empty() && origin.properties.is_empty());
    let gitlab = json!({
        "id": 9, "path": "cli", "path_with_namespace": "group/sub/cli",
        "web_url": "https://gitlab.com/group/sub/cli", "visibility": "public"
    });
    let origin = read(Forge::GitLab, "group/sub/cli", &gitlab).unwrap();
    assert_eq!(
        (origin.owner.as_str(), origin.repository.as_str()),
        ("group/sub", "group/sub/cli")
    );
}

#[test]
fn a_poll_finds_each_forge_s_published_releases_newest_first_with_the_validators() {
    let expected = [
        [
            "github.com/16408992/nightly",
            "github.com/16408992/v0.12.6",
            "github.com/16408992/stable",
        ],
        [
            "gitlab.com/34675721/v1.126.0",
            "gitlab.com/34675721/v1.125.0",
            "gitlab.com/34675721/v1.124.0",
        ],
        [
            "codeberg.org/73144/v17.0.1",
            "codeberg.org/73144/v16.0.7",
            "codeberg.org/73144/v15.0.11",
        ],
    ];
    for (sent, expected) in SENT.into_iter().zip(expected) {
        let releases = serde_json::from_str(sent.3).unwrap();
        let found = polled(sent, &releases).unwrap();
        let identities: Vec<&str> = found
            .events
            .iter()
            .map(|event| event.identity().as_str())
            .collect();
        assert_eq!(identities, expected);
        assert_eq!(found.events[0].prerelease(), sent.0 == Forge::GitHub);
        assert_eq!(found.events[1].fixed_time(), sent.0 != Forge::GitLab);
        assert_eq!(found.etag.as_deref(), Some(ETAG));
        assert_eq!(found.last_modified.as_deref(), Some(MODIFIED));
    }
}

#[test]
fn a_release_waits_until_it_is_published() {
    let mut drafts: Value = serde_json::from_str(SENT[0].3).unwrap();
    drafts[0]["draft"] = json!(true);
    drafts[1]["published_at"] = json!(null);
    assert_eq!(
        polled(SENT[0], &drafts).unwrap_err(),
        "GitHub's releases could not be read: a published release has no publication time"
    );
    drafts[1]["draft"] = json!(true);
    assert_eq!(polled(SENT[0], &drafts).unwrap().events.len(), 1);
    let mut upcoming: Value = serde_json::from_str(SENT[1].3).unwrap();
    upcoming[0]["upcoming_release"] = json!(true);
    assert_eq!(polled(SENT[1], &upcoming).unwrap().events.len(), 2);
}

#[test]
fn one_release_is_read_by_its_tag_and_becomes_its_event() {
    for ((forge, path, repository, releases), tag) in
        SENT.into_iter().zip(["v0.12.6", "v1.125.0", "v16.0.7"])
    {
        let releases: Value = serde_json::from_str(releases).unwrap();
        let repository = described(forge, path, answer(200, repository))
            .unwrap()
            .repository;
        let mut sent = releases[1].clone();
        let rule = PrereleaseRule::default();
        let read = tagged(forge, path, tag, answer(200, &sent.to_string())).unwrap();
        let event = forge.of_release(&repository, &read, rule).unwrap().unwrap();
        assert_eq!(event.version(), Some(tag));
        sent["draft"] = json!(true);
        sent["upcoming_release"] = json!(true);
        let read = tagged(forge, path, tag, answer(200, &sent.to_string())).unwrap();
        assert_eq!(forge.of_release(&repository, &read, rule), Ok(None));
    }
}

#[test]
fn a_refusal_says_what_was_asked_and_a_rate_limit_that_it_is_one() {
    for (forge, path, ..) in SENT {
        let api = forge.api();
        let refusals = |answer: &Response| {
            [
                (
                    api.repository,
                    described(forge, path, answer.clone()).unwrap_err(),
                ),
                (
                    api.release,
                    tagged(forge, path, "v1", answer.clone()).unwrap_err(),
                ),
                (
                    api.releases,
                    released(forge, path, answer.clone()).err().unwrap(),
                ),
            ]
        };
        for (what, refusal) in refusals(&answer(404, "{}")) {
            assert_eq!(
                refusal,
                Unpolled::Answered {
                    status: 404,
                    reason: format!(
                        "{what} was answered with 404; check the names and ids the config gives"
                    ),
                }
            );
        }
        let limited = Response {
            headers: Headers::received([("Retry-After", "30")]),
            ..answer(403, "")
        };
        for (what, refusal) in refusals(&limited) {
            assert_eq!(
                refusal,
                Unpolled::RateLimited(format!(
                    "{what} could not be read: the forge's rate limit was reached; the limit resets in 30s"
                ))
            );
        }
    }
    for tag in ["..", ".", ""] {
        let refused = tagged(Forge::GitHub, "o/r", tag, answer(200, "{}")).unwrap_err();
        assert!(
            refused
                .into_reason()
                .contains("it names nothing the forge has"),
            "{tag}"
        );
    }
}

#[test]
fn the_requests_ask_conditionally_with_herald_s_user_agent_and_the_source_s_token() {
    let cursor = Cursor {
        etag: Some(ETAG.to_owned()),
        last_modified: Some(MODIFIED.to_owned()),
        ..Cursor::default()
    };
    let agent = "User-Agent: herald/«version» (+https://github.com/nightworksio/herald)";
    let named = |name: &'static str| Token::Named(Secret::named(name, "hunter2"));
    let run = |name: &'static str| Token::Run(Secret::named(name, "hunter2"));
    let shown = |origin: &Origin, token: &Token, cursor: Option<&Cursor>| {
        let http = ScriptedHttp::new(vec![answer(304, "")]);
        let _ = pollster::block_on(origin.releases(&http as &dyn DynHttp, Some(token), cursor));
        assert_eq!(http.requests()[0].most, Some(herald_wire::PARSE_LIMIT));
        let mut lines: Vec<String> = unversioned(&http.requests()[0].shown())
            .lines()
            .map(ToOwned::to_owned)
            .collect();
        lines[1..].sort();
        lines
    };
    assert_eq!(
        shown(
            &origin(Forge::GitHub, "neovim/neovim", None),
            &run("GITHUB_TOKEN"),
            Some(&cursor)
        ),
        [
            "GET https://api.github.com/repos/neovim/neovim/releases?per_page=30",
            "Accept: application/vnd.github+json",
            "Authorization: Bearer [REDACTED:GITHUB_TOKEN]",
            "If-Modified-Since: Sat, 31 Oct 2026 05:17:30 GMT",
            "If-None-Match: W/\"abc\"",
            agent,
            "X-GitHub-Api-Version: 2022-11-28",
        ]
    );
    assert_eq!(
        shown(
            &origin(Forge::GitLab, "gitlab-org/cli", None),
            &named("GITLAB_TOKEN"),
            None
        ),
        [
            "GET https://gitlab.com/api/v4/projects/gitlab-org%2Fcli/releases?per_page=30",
            "Accept: application/json",
            "Authorization: Bearer [REDACTED:GITLAB_TOKEN]",
            agent,
        ]
    );
    assert_eq!(
        shown(
            &origin(Forge::Forgejo, "forgejo/forgejo", None),
            &named("CODEBERG_TOKEN"),
            None
        ),
        [
            "GET https://codeberg.org/api/v1/repos/forgejo/forgejo/releases?limit=30",
            "Accept: application/json",
            "Authorization: token [REDACTED:CODEBERG_TOKEN]",
            agent,
        ]
    );
}

#[test]
fn a_repository_and_a_release_are_asked_for_under_the_api_the_config_names() {
    let asked = |forge, path, api, token: Option<&Token>| {
        let origin = origin(forge, path, Some(api));
        let http = ScriptedHttp::new(vec![answer(404, ""), answer(404, "")]);
        let _ = pollster::block_on(origin.described(&http as &dyn DynHttp, token));
        let _ = pollster::block_on(origin.release(&http as &dyn DynHttp, ("release/1 2", token)));
        let shown: Vec<String> = http.requests().iter().map(Asking::shown).collect();
        let urls: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
        (urls, shown.concat())
    };
    let (urls, _) = asked(
        Forge::GitHub,
        "neovim/neovim",
        "https://ghe.example/api/v3/",
        None,
    );
    assert_eq!(
        urls,
        [
            "https://ghe.example/api/v3/repos/neovim/neovim",
            "https://ghe.example/api/v3/repos/neovim/neovim/releases/tags/release%2F1%202",
        ]
    );
    let run = Token::Run(Secret::named("CI_JOB_TOKEN", "hunter2"));
    let (urls, shown) = asked(
        Forge::GitLab,
        "gitlab-org/cli",
        "https://gitlab.example/api/v4/",
        Some(&run),
    );
    assert_eq!(
        urls,
        [
            "https://gitlab.example/api/v4/projects/gitlab-org%2Fcli",
            "https://gitlab.example/api/v4/projects/gitlab-org%2Fcli/releases/release%2F1%202",
        ]
    );
    assert_eq!(
        shown.matches("JOB-TOKEN: [REDACTED:CI_JOB_TOKEN]").count(),
        2,
        "{shown}"
    );
}

#[test]
fn a_next_page_outside_the_api_is_not_asked_for_and_cuts_the_read() {
    let (forge, path, repository, releases) = SENT[0];
    let repository = described(forge, path, answer(200, repository))
        .unwrap()
        .repository;
    let elsewhere = Response {
        headers: Headers::received([("Link", "<https://evil.example/p2>; rel=\"next\"")]),
        ..answer(200, releases)
    };
    let http = ScriptedHttp::new(vec![elsewhere]);
    let cursor = Cursor {
        reached: BTreeMap::from([(RELEASES.to_owned(), jiff::Timestamp::UNIX_EPOCH)]),
        ..Cursor::default()
    };
    let read = pollster::block_on(origin(forge, path, None).releases(
        &http as &dyn DynHttp,
        None,
        Some(&cursor),
    ))
    .unwrap()
    .polled(forge, &repository, PrereleaseRule::default())
    .unwrap();
    assert_eq!((read.events.len(), read.cut), (3, true));
    assert_eq!(http.requests().len(), 1);
}

#[test]
fn the_newest_release_read_stays_so_once_it_is_deleted() {
    let since: jiff::Timestamp = "2030-01-01T00:00:00Z".parse().unwrap();
    let cursor = Cursor {
        reached: BTreeMap::from([(RELEASES.to_owned(), since)]),
        ..Cursor::default()
    };
    let (forge, path, repository, releases) = SENT[0];
    let repository = described(forge, path, answer(200, repository))
        .unwrap()
        .repository;
    let http = ScriptedHttp::new(vec![answer(200, releases)]);
    let read = pollster::block_on(origin(forge, path, None).releases(
        &http as &dyn DynHttp,
        None,
        Some(&cursor),
    ))
    .unwrap()
    .polled(forge, &repository, PrereleaseRule::default())
    .unwrap();
    assert_eq!(read.reached[RELEASES], since);
}

proptest! {
    #[test]
    fn any_bytes_are_a_repository_and_releases_or_an_error(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        for forge in Forge::ALL {
            let sent = || Response::new(200, Headers::new(), bytes.clone());
            let _ = described(forge, "o/r", sent());
            let _ = released(forge, "o/r", sent());
            let _ = tagged(forge, "o/r", "v1", sent());
        }
    }
}
