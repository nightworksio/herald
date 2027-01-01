use std::collections::BTreeMap;

use herald_core::{Checks, Review, Visibility};
use herald_kinds::Queue as _;
use herald_testing::ScriptedHttp;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::*;

fn answer(status: u16, body: &Value) -> Response {
    Response {
        most: usize::MAX,
        status,
        headers: Headers::received(vec![("ETag".to_owned(), "\"e\"".to_owned())]),
        body: Some(body.to_string().into_bytes()),
    }
}

fn member(id: &str, path: &str, visibility: Visibility) -> Listed {
    Listed {
        id: id.to_owned(),
        name: path.rsplit('/').next().unwrap_or(path).to_owned(),
        path: path.to_owned(),
        topics: Vec::new(),
        properties: BTreeMap::new(),
        visibility,
        archived: false,
        fork: false,
        template: false,
        language: None,
        linked: None,
    }
}

fn members() -> Vec<Listed> {
    vec![
        member("1", "o/app", Visibility::Public),
        member("2", "o/vault", Visibility::Private),
    ]
}

fn scoped(forge: Forge, tokened: bool) -> Scoped {
    let options = SourceOptions {
        owner: Some("o".to_owned()),
        ..SourceOptions::default()
    };
    let owned = Owned::new(forge, ("o", None), &options, (None, 0));
    Scoped::new(
        (forge, "o"),
        &options,
        tokened.then(|| Token::Named(Secret::named("TOKEN", "t"))),
        ("https://api.github.com/graphql".to_owned(), owned),
    )
}

fn asked(owner: Owner, members: &[Listed], most: Most) -> Asked<'_> {
    Asked {
        most,
        scope: Some(Scope {
            owner,
            members,
            narrowed: false,
        }),
        stated: false,
        files: false,
        queue: false,
    }
}

fn found(number: u64, repository: &str) -> Value {
    json!({
        "number": number, "title": "t", "state": "open", "pull_request": {},
        "html_url": format!("https://github.com/{repository}/pull/{number}"),
        "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
        "user": { "login": "dependabot[bot]", "type": "Bot" }, "labels": [{ "name": "deps" }],
        "repository_url": format!("https://api.github.com/repos/{repository}")
    })
}

fn searched(total: usize, items: &[Value]) -> Value {
    json!({ "total_count": total, "items": items })
}

fn urls(http: &ScriptedHttp) -> Vec<String> {
    let urls: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(crate::declared::unknown(&urls), Vec::<String>::new());
    urls
}

fn opened(scoped: &Scoped, http: &ScriptedHttp, asked: Asked<'_>) -> Vec<Pull> {
    pollster::block_on(scoped.opened(http, asked)).unwrap()
}

#[test]
fn github_searches_the_owner_once_keeps_its_members_rows_and_reads_them_by_one_graphql() {
    let scoped = scoped(Forge::GitHub, true);
    let members = members();
    let node = |number: u64| {
        json!({ "number": number, "title": "read", "url": "https://github.com/o/app/pull/1",
            "isDraft": false, "createdAt": "2026-11-18T10:00:00Z",
            "updatedAt": "2026-11-18T11:00:00Z", "reviewDecision": "APPROVED",
            "headRefOid": "abc" })
    };
    let http = ScriptedHttp::new(vec![
        answer(
            200,
            &searched(
                3,
                &[
                    found(1, "O/App"),
                    found(2, "o/vault"),
                    found(3, "o/other"),
                    found(5, "o/app"),
                ],
            ),
        ),
        answer(
            200,
            &json!({ "data": {
                "r0": { "visibility": "PRIVATE", "p0": node(1), "p1": node(5) },
                "r1": { "visibility": "PUBLIC", "p0": node(2) }
            } }),
        ),
    ]);
    let pulls = opened(
        &scoped,
        &http,
        asked(Owner::Organization, &members, Most::default()),
    );
    assert_eq!(
        urls(&http),
        [
            "https://api.github.com/search/issues?q=is%3Apr+is%3Aopen+org%3Ao&sort=updated&order=desc&per_page=100&page=1",
            "https://api.github.com/graphql",
        ]
    );
    let body = http.bodies().pop().unwrap();
    assert_eq!(
        body["variables"],
        json!({ "o0": "o", "n0": "app", "o1": "o", "n1": "vault" })
    );
    assert!(
        body["query"]
            .as_str()
            .unwrap()
            .contains("p1: pullRequest(number: 5)"),
        "{body}"
    );
    let query = body["query"].as_str().unwrap();
    assert!(
        query.contains("r1: repository(owner: $o1, name: $n1)"),
        "{query}"
    );
    let read: Vec<(u64, &str, &str, Visibility, Review)> = pulls
        .iter()
        .map(|pull| {
            (
                pull.number,
                pull.project.as_str(),
                pull.repository.as_str(),
                pull.visibility,
                pull.review,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (1, "app", "o/app", Visibility::Private, Review::Approved),
            (5, "app", "o/app", Visibility::Private, Review::Approved),
            (2, "vault", "o/vault", Visibility::Private, Review::Approved),
        ]
    );
}

#[test]
fn a_user_is_searched_by_user_and_a_repository_graphql_cannot_read_is_left_out() {
    let scoped = scoped(Forge::GitHub, true);
    let members = members();
    let http = ScriptedHttp::new(vec![
        answer(200, &searched(1, &[found(4, "o/app")])),
        answer(200, &json!({ "data": { "r0": null } })),
    ]);
    let pulls = opened(
        &scoped,
        &http,
        asked(Owner::User, &members, Most::default()),
    );
    assert_eq!(pulls, Vec::<Pull>::new());
    assert!(urls(&http)[0].contains("q=is%3Apr+is%3Aopen+user%3Ao&"));
}

#[test]
fn past_what_github_s_search_lists_each_repository_is_listed_on_its_own() {
    let scoped = scoped(Forge::GitHub, false);
    let members = members();
    let row = |number: u64, repository: &str| {
        json!({ "number": number, "title": "t", "state": "open",
            "html_url": format!("https://github.com/{repository}/pull/{number}"),
            "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
            "head": { "ref": "fix", "sha": "abc" } })
    };
    let http = ScriptedHttp::new(vec![
        answer(200, &searched(SEARCHED + 1, &[found(1, "o/app")])),
        answer(200, &json!([row(5, "o/app"), row(6, "o/app")])),
        answer(200, &json!([row(7, "o/vault")])),
    ]);
    let most = Most { open: 3, pulls: 0 };
    let pulls = opened(&scoped, &http, asked(Owner::Organization, &members, most));
    let read: Vec<(u64, &str, Visibility, bool)> = pulls
        .iter()
        .map(|pull| {
            (
                pull.number,
                pull.project.as_str(),
                pull.visibility,
                pull.unread,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (5, "app", Visibility::Public, true),
            (6, "app", Visibility::Public, true),
            (7, "vault", Visibility::Private, true),
        ]
    );
    assert_eq!(
        &urls(&http)[1..],
        [
            "https://api.github.com/repos/o/app/pulls?state=open&sort=updated&direction=desc&per_page=100&page=1",
            "https://api.github.com/repos/o/vault/pulls?state=open&sort=updated&direction=desc&per_page=100&page=1",
        ]
    );
}

#[test]
fn listing_each_repository_stops_once_it_listed_the_most() {
    let scoped = scoped(Forge::GitLab, false);
    let members = members();
    let request = json!({ "iid": 1, "title": "t", "state": "opened", "web_url": "https://gitlab.com/o/app/-/merge_requests/1",
        "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z" });
    let http = ScriptedHttp::new(vec![answer(200, &json!([request]))]);
    let most = Most { open: 1, pulls: 1 };
    let pulls = opened(&scoped, &http, asked(Owner::User, &members, most));
    assert_eq!(pulls.len(), 1);
    assert_eq!(
        urls(&http),
        [
            "https://gitlab.com/api/v4/projects/o%2Fapp/merge_requests?state=opened&order_by=updated_at&sort=desc&per_page=100&page=1"
        ]
    );
}

#[test]
fn a_gitlab_group_lists_its_merge_requests_once_each_placed_by_its_project_id() {
    let scoped = scoped(Forge::GitLab, true);
    let members = members();
    let request = |iid: u64, project: u64| {
        json!({ "iid": iid, "title": "t", "state": "opened", "web_url": "https://gitlab.com/o/x/-/merge_requests/1",
            "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
            "detailed_merge_status": "mergeable", "project_id": project })
    };
    let unplaced = json!({ "iid": 9, "title": "t", "state": "opened", "web_url": "https://gitlab.com/o/x/-/merge_requests/9",
        "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z" });
    let http = ScriptedHttp::new(vec![answer(
        200,
        &json!([request(1, 2), request(2, 3), unplaced]),
    )]);
    let pulls = opened(
        &scoped,
        &http,
        asked(Owner::Organization, &members, Most::default()),
    );
    let read: Vec<(u64, &str, Checks)> = pulls
        .iter()
        .map(|pull| (pull.number, pull.repository.as_str(), pull.checks.clone()))
        .collect();
    assert_eq!(read, [(1, "o/vault", Checks::Passed)]);
    assert_eq!(
        urls(&http),
        [
            "https://gitlab.com/api/v4/groups/o/merge_requests?state=opened&scope=all&order_by=updated_at&sort=desc&per_page=100&page=1"
        ]
    );
}

#[test]
fn forgejo_searches_the_owner_reads_each_pull_request_first_and_the_rest_past_its_most_unread() {
    let scoped = scoped(Forge::Forgejo, true);
    let members = members();
    let issue = |number: u64, id: u64| {
        json!({ "number": number, "title": "t", "state": "open",
            "html_url": format!("https://codeberg.org/o/app/pulls/{number}"),
            "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
            "repository": { "id": id }, "pull_request": { "draft": number == 2 } })
    };
    let not_a_pull = json!({ "number": 8, "title": "t", "state": "open", "html_url": "https://codeberg.org/o/app/issues/8",
        "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
        "repository": { "id": 1 } });
    let http = ScriptedHttp::new(vec![
        answer(200, &json!([issue(1, 1), issue(2, 1), not_a_pull])),
        answer(200, &json!([])),
        answer(
            200,
            &json!({ "number": 1, "title": "t", "state": "open", "html_url": "https://codeberg.org/o/app/pulls/1",
                "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
                "mergeable": true, "head": { "ref": "fix", "sha": "abc" },
                "requested_reviewers": [{ "login": "bob" }] }),
        ),
        answer(200, &json!([])),
        answer(
            200,
            &json!({ "statuses": [{ "context": "ci", "status": "success" }] }),
        ),
    ]);
    let most = Most {
        open: 3 * PAGE,
        pulls: 1,
    };
    let pulls = opened(&scoped, &http, asked(Owner::Organization, &members, most));
    assert_eq!(
        urls(&http),
        [
            "https://codeberg.org/api/v1/repos/issues/search?type=pulls&state=open&owner=o&limit=100&page=1",
            "https://codeberg.org/api/v1/repos/issues/search?type=pulls&state=open&owner=o&limit=100&page=2",
            "https://codeberg.org/api/v1/repos/o/app/pulls/1",
            "https://codeberg.org/api/v1/repos/o/app/pulls/1/reviews?limit=100",
            "https://codeberg.org/api/v1/repos/o/app/commits/abc/status?limit=100",
        ]
    );
    let first = pulls.first().unwrap();
    assert_eq!(
        (
            first.head.as_deref(),
            first.review,
            first.checks.clone(),
            first.reviewers.clone()
        ),
        (
            Some("abc"),
            Review::Requested,
            Checks::Passed,
            vec!["bob".to_owned()]
        )
    );
    let second = pulls.get(1).unwrap();
    assert_eq!((second.draft, second.unread), (true, true));
}

#[test]
fn a_kept_listing_asks_each_page_conditionally_and_finds_it_unchanged() {
    let scoped = scoped(Forge::GitHub, true);
    let members = members();
    let kept = [Validators {
        etag: Some("\"e\"".to_owned()),
        last_modified: None,
    }];
    let http = ScriptedHttp::new(vec![Response::new(304, Headers::new(), Vec::new())]);
    let listed = pollster::block_on(scoped.listed(
        &http,
        asked(Owner::Organization, &members, Most::default()),
        &kept,
    ))
    .unwrap();
    assert_eq!(listed, Relisted::Unchanged);
    assert_eq!(http.asked()[0].1.as_deref(), Some("\"e\""));
    let http = ScriptedHttp::new(vec![answer(200, &searched(1, &[found(1, "o/app")]))]);
    let listed = pollster::block_on(scoped.listed(
        &http,
        asked(Owner::Organization, &members, Most::default()),
        &[],
    ))
    .unwrap();
    let Relisted::Listed {
        pulls, validators, ..
    } = listed
    else {
        panic!("{listed:?}");
    };
    assert_eq!(pulls.first().unwrap().head, None);
    assert_eq!(validators.first().unwrap().etag.as_deref(), Some("\"e\""));
}

#[test]
fn asked_without_its_scope_it_reads_nothing_and_says_it_is_scoped() {
    let scoped = scoped(Forge::GitHub, true);
    let http = ScriptedHttp::new(Vec::new());
    assert_eq!(opened(&scoped, &http, Asked::default()), Vec::<Pull>::new());
    let listed = pollster::block_on(scoped.listed(&http, Asked::default(), &[])).unwrap();
    assert_eq!(listed, Relisted::Unchanged);
    assert_eq!(http.asked().len(), 0);
    assert!(scoped.scoped());
}

#[test]
fn a_kept_completion_reads_each_changed_pull_request_through_its_own_repository() {
    let scoped = scoped(Forge::GitLab, true);
    let pull = Pull {
        project: "app".to_owned(),
        repository: "o/app".to_owned(),
        visibility: Visibility::Public,
        number: 1,
        title: "t".to_owned(),
        url: "https://gitlab.com/o/app/-/merge_requests/1".to_owned(),
        author: None,
        bot: false,
        draft: false,
        labels: Vec::new(),
        opened: "2026-11-18T10:00:00Z".parse().unwrap(),
        updated: "2026-11-18T11:00:00Z".parse().unwrap(),
        review: Review::Unasked,
        reviewers: Vec::new(),
        checks: Checks::Absent,
        mergeable: herald_core::Mergeable::Unknown,
        queue: None,
        forge: None,
        head: None,
        unread: false,
        base: None,
        files: None,
        areas: Vec::new(),
        head_branch: None,
        milestone: None,
        association: None,
        flips: Vec::new(),
    };
    let http = ScriptedHttp::new(Vec::new());
    let read =
        pollster::block_on(scoped.completed(&http, Asked::default(), vec![pull.clone()])).unwrap();
    assert_eq!(read, [pull]);
}

#[test]
fn a_failed_scope_query_fails_the_read() {
    let scoped = scoped(Forge::GitHub, true);
    let members = members();
    let http = ScriptedHttp::new(vec![answer(500, &json!({}))]);
    let failed = pollster::block_on(
        scoped.opened(&http, asked(Owner::Organization, &members, Most::default())),
    );
    assert!(
        matches!(&failed, Err(Unpolled::Answered { status: 500, reason }) if reason.starts_with(GITHUB)),
        "{failed:?}"
    );
}

#[test]
fn a_scope_query_costs_its_pages_and_what_reads_its_pull_requests_in_full() {
    let most = Most {
        open: 1500,
        pulls: 20,
    };
    let costs: Vec<(&str, usize, bool, bool, bool)> = [
        (Forge::GitHub, true),
        (Forge::GitHub, false),
        (Forge::GitLab, true),
        (Forge::Forgejo, false),
    ]
    .into_iter()
    .map(|(forge, tokened)| {
        let cost = scope_cost(forge, tokened, most);
        (
            cost.path,
            cost.requests,
            cost.detailed,
            cost.mergeability,
            cost.scoped,
        )
    })
    .collect();
    assert_eq!(
        costs,
        [
            ("search", 20, false, true, true),
            ("search", 70, true, false, true),
            ("group listing", 15, false, true, true),
            ("issue search", 75, true, true, true),
        ]
    );
}

#[test]
fn a_search_finding_as_many_as_it_lists_is_not_listed_repository_by_repository() {
    let scoped = scoped(Forge::GitHub, true);
    let members = members();
    let http = ScriptedHttp::new(vec![
        answer(200, &searched(SEARCHED, &[found(1, "o/app")])),
        answer(
            200,
            &json!({ "data": { "r0": { "visibility": "PUBLIC" } } }),
        ),
    ]);
    opened(
        &scoped,
        &http,
        asked(Owner::Organization, &members, Most::default()),
    );
    assert_eq!(urls(&http).len(), 2);
}

#[test]
fn a_full_page_of_a_group_s_merge_requests_is_followed_by_the_next() {
    let scoped = scoped(Forge::GitLab, true);
    let members = members();
    let page: Vec<Value> = (1..=PAGE as u64)
        .map(|iid| {
            json!({ "iid": iid, "title": "t", "state": "opened", "web_url": "https://gitlab.com/o/app/-/merge_requests/1",
                "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
                "project_id": 1 })
        })
        .collect();
    let http = ScriptedHttp::new(vec![answer(200, &json!(page)), answer(200, &json!([]))]);
    let pulls = opened(
        &scoped,
        &http,
        asked(Owner::Organization, &members, Most::default()),
    );
    assert_eq!(pulls.len(), PAGE);
    assert_eq!(urls(&http).len(), 2);
}

#[test]
fn a_query_lists_at_most_what_its_forge_s_query_lists() {
    assert_eq!(queried(Forge::GitHub, SEARCHED + 1), SEARCHED);
    assert_eq!(queried(Forge::GitHub, SEARCHED), SEARCHED);
    assert_eq!(queried(Forge::GitLab, SEARCHED + 1), SEARCHED + 1);
    assert_eq!(queried(Forge::Forgejo, SEARCHED + 1), SEARCHED + 1);
}

/// An open pull request `#1` of the repository at `path`, read from a
/// listing.
fn pull_of(path: &str) -> Pull {
    Pull {
        project: "app".to_owned(),
        repository: path.to_owned(),
        visibility: Visibility::Private,
        number: 1,
        title: "t".to_owned(),
        url: format!("https://codeberg.org/{path}/pulls/1"),
        author: None,
        bot: false,
        draft: false,
        labels: Vec::new(),
        opened: "2026-11-18T10:00:00Z".parse().unwrap(),
        updated: "2026-11-18T11:00:00Z".parse().unwrap(),
        review: Review::Unasked,
        reviewers: Vec::new(),
        checks: Checks::Absent,
        mergeable: herald_core::Mergeable::Unknown,
        queue: None,
        forge: None,
        head: None,
        unread: false,
        base: None,
        files: None,
        areas: Vec::new(),
        head_branch: None,
        milestone: None,
        association: None,
        flips: Vec::new(),
    }
}

#[test]
fn a_kept_completion_of_a_pull_request_whose_head_is_known_reads_only_its_reviews_and_checks() {
    let scoped = scoped(Forge::Forgejo, true);
    let mut pull = Pull {
        head: Some("abc".to_owned()),
        ..pull_of("o/app")
    };
    let http = ScriptedHttp::new(vec![
        answer(200, &json!([])),
        answer(
            200,
            &json!({ "statuses": [{ "context": "ci", "status": "success" }] }),
        ),
    ]);
    let read =
        pollster::block_on(scoped.completed(&http, Asked::default(), vec![pull.clone()])).unwrap();
    assert_eq!(
        urls(&http),
        [
            "https://codeberg.org/api/v1/repos/o/app/pulls/1/reviews?limit=100",
            "https://codeberg.org/api/v1/repos/o/app/commits/abc/status?limit=100",
        ]
    );
    pull.checks = Checks::Passed;
    assert_eq!(read[0].checks, pull.checks);
    assert_eq!(read[0].head, pull.head);
}

#[test]
fn a_placed_row_is_seen_as_its_member_is_whatever_the_listing_said() {
    let scoped = scoped(Forge::GitHub, false);
    let members = members();
    for (said, path, seen) in [
        ("private", "o/app", Visibility::Public),
        ("public", "o/vault", Visibility::Private),
    ] {
        let mut listed = found(1, path);
        listed["base"] = json!({ "ref": "main", "repo": { "id": 1, "visibility": said } });
        let http = ScriptedHttp::new(vec![answer(200, &searched(1, &[listed]))]);
        let most = Most { open: 1, pulls: 0 };
        let pulls = opened(&scoped, &http, asked(Owner::Organization, &members, most));
        assert_eq!(
            (pulls[0].repository.as_str(), pulls[0].visibility),
            (path, seen)
        );
    }
}

#[test]
fn a_search_that_does_not_say_how_many_it_found_is_refused() {
    let scoped = scoped(Forge::GitHub, true);
    let members = members();
    for unsaid in [
        json!({}),
        json!({ "items": [found(1, "o/app")] }),
        json!({ "total_count": null, "items": [] }),
    ] {
        let http = ScriptedHttp::new(vec![answer(200, &unsaid)]);
        let refused = pollster::block_on(
            scoped.opened(&http, asked(Owner::Organization, &members, Most::default())),
        );
        assert_eq!(
            refused,
            Err(Unpolled::Unreadable(format!(
                "{GITHUB} could not be read: the forge's answer is not the JSON it should be"
            )))
        );
    }
}

#[test]
fn a_search_item_whose_repository_cannot_be_told_is_left_out() {
    let scoped = scoped(Forge::GitHub, false);
    let members = members();
    let mut unplaced = found(1, "o/app");
    unplaced["repository_url"] = json!("app");
    let mut placed = found(2, "o/app");
    placed["milestone"] = json!({ "title": "v2.0" });
    placed["author_association"] = json!("MEMBER");
    let http = ScriptedHttp::new(vec![answer(200, &searched(2, &[unplaced, placed]))]);
    let most = Most { open: 9, pulls: 0 };
    let pulls = opened(&scoped, &http, asked(Owner::Organization, &members, most));
    let read: Vec<_> = pulls
        .iter()
        .map(|pull| (pull.number, pull.milestone.as_deref(), pull.association))
        .collect();
    assert_eq!(
        read,
        [(2, Some("v2.0"), Some(herald_core::Association::Member))]
    );
}

#[test]
fn a_count_a_forge_other_than_github_gives_never_lists_each_repository() {
    for (forge, header) in [
        (Forge::GitLab, "X-Total"),
        (Forge::Forgejo, "X-Total-Count"),
    ] {
        let members = members();
        let counted = Response {
            headers: Headers::received([(header, "5000")]),
            ..answer(200, &json!([]))
        };
        let http = ScriptedHttp::new(vec![counted]);
        let asked = asked(Owner::Organization, &members, Most::default());
        assert_eq!(opened(&scoped(forge, true), &http, asked), []);
        assert_eq!(http.asked().len(), 1);
    }
}

#[test]
fn github_s_search_is_asked_for_no_more_than_it_lists() {
    assert_eq!(queried(Forge::GitHub, 5), 5);
    assert_eq!(queried(Forge::GitHub, SEARCHED), SEARCHED);
    assert_eq!(queried(Forge::GitHub, SEARCHED + 1), SEARCHED);
    assert_eq!(queried(Forge::GitLab, SEARCHED + 1), SEARCHED + 1);
}

#[test]
fn an_owner_s_member_s_changed_paths_are_read_from_that_member_once() {
    for (forge, wanted) in [
        (
            Forge::GitHub,
            "https://api.github.com/repos/o/app/pulls/7/files?per_page=100",
        ),
        (
            Forge::Forgejo,
            "https://codeberg.org/api/v1/repos/o/app/pulls/7/files?limit=100",
        ),
    ] {
        let http = ScriptedHttp::new(vec![answer(
            200,
            &json!([{"filename": "web/a.ts", "status": "added"}]),
        )]);
        let changed = pollster::block_on(scoped(forge, true).changed(&http, ("o/app", 7))).unwrap();
        assert!(changed.whole, "{forge:?}");
        assert_eq!(
            changed.paths.into_iter().collect::<Vec<_>>(),
            ["web/a.ts"],
            "{forge:?}"
        );
        let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
        assert_eq!(asked, [wanted], "{forge:?}");
    }
}

#[test]
fn an_owner_s_member_reads_its_own_codeowners_and_names_are_looked_up_under_the_owner_s_api() {
    let scoped = scoped(Forge::GitLab, true);
    assert_eq!(herald_kinds::Queue::repository(&scoped), None);
    let codeowning = herald_kinds::Codeowning {
        paths: vec!["CODEOWNERS".to_owned()],
        reference: herald_core::CodeownersRef::Default,
        most: 1024,
        most_areas: 200,
    };
    let http = ScriptedHttp::new(vec![answer(404, &json!({}))]);
    let found = pollster::block_on(herald_kinds::Queue::codeowners(
        &scoped,
        &http,
        ("o/app", None),
        (&codeowning, None),
    ))
    .unwrap();
    assert!(found.is_none());
    let http_group = ScriptedHttp::new(vec![answer(200, &json!([])), answer(200, &json!({}))]);
    let kind = pollster::block_on(herald_kinds::Queue::named(&scoped, &http_group, "@o"));
    assert_eq!(kind, Ok(herald_core::AreaKind::Group));
    let asked: Vec<String> = http
        .asked()
        .into_iter()
        .chain(http_group.asked())
        .map(|(url, _)| url)
        .collect();
    assert_eq!(
        asked,
        [
            "https://gitlab.com/api/v4/projects/o%2Fapp/repository/files/CODEOWNERS/raw?ref=HEAD",
            "https://gitlab.com/api/v4/users?username=o",
            "https://gitlab.com/api/v4/groups/o"
        ]
    );
}

#[test]
fn an_owner_source_reads_its_owner_s_teams_once_under_its_api() {
    let scoped = scoped(Forge::GitHub, true);
    assert_eq!(scoped.team_owner(), "https://api.github.com o");
    let http = ScriptedHttp::new(vec![answer(403, &json!({}))]);
    assert_eq!(
        pollster::block_on(scoped.teams(&http)),
        Ok(herald_kinds::Teamed::Refused(
            super::super::teams::permission(Forge::GitHub)
        ))
    );
    assert_eq!(
        http.asked()
            .into_iter()
            .map(|(url, _)| url)
            .collect::<Vec<_>>(),
        ["https://api.github.com/orgs/o/teams?per_page=100"]
    );
}

#[test]
fn a_gitlab_group_read_with_the_queue_reads_each_project_s_trains_once() {
    let scoped = scoped(Forge::GitLab, true);
    let members = members();
    let request = |iid: u64| {
        json!({ "iid": iid, "title": "t", "state": "opened", "web_url": "https://gitlab.com/o/vault/-/merge_requests/1",
            "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
            "project_id": 2 })
    };
    let trains = json!([{ "merge_request": { "iid": 4 }, "status": "merging",
        "target_branch": "main", "created_at": "2026-11-18T10:00:00Z" }]);
    let http = ScriptedHttp::new(vec![
        answer(200, &json!([request(1), request(4)])),
        answer(200, &trains),
    ]);
    let mut asking = asked(Owner::Organization, &members, Most::default());
    asking.queue = true;
    let pulls = opened(&scoped, &http, asking);
    let read: Vec<(u64, Option<herald_core::QueueState>)> = pulls
        .iter()
        .map(|pull| (pull.number, pull.queue.as_ref().map(|entry| entry.state)))
        .collect();
    assert_eq!(
        read,
        [(1, None), (4, Some(herald_core::QueueState::Merging))]
    );
    assert_eq!(
        urls(&http)[1],
        "https://gitlab.com/api/v4/projects/o%2Fvault/merge_trains?scope=active&sort=asc&per_page=100"
    );
    let most = Most {
        open: 300,
        pulls: 20,
    };
    assert_eq!(
        scope_cost(Forge::GitLab, true, most).queue,
        herald_kinds::QueueRead::Requests(300)
    );
}

#[test]
fn an_owner_s_member_reads_its_own_milestones_seen_as_asked() {
    let queue = scoped(Forge::GitHub, true);
    let milestone = json!([{
        "id": 1, "number": 1, "title": "v2.0", "description": null, "state": "open",
        "open_issues": 1, "closed_issues": 3, "created_at": "2026-10-01T08:00:00Z",
        "updated_at": "2026-10-02T08:00:00Z", "closed_at": null, "due_on": null,
        "html_url": "https://github.com/o/vault/milestone/1",
    }]);
    let http = ScriptedHttp::new(vec![answer(200, &milestone)]);
    let glob = herald_core::Glob::new("v2.*").unwrap();
    let vault = herald_core::Headed {
        source: 0,
        path: "o/vault".to_owned(),
        visibility: Visibility::Private,
        picked: false,
        group: false,
    };
    let header = pollster::block_on(queue.milestoned(
        &http,
        (&vault, &glob),
        (
            herald_core::HeaderRead {
                header: true,
                issues: false,
            },
            jiff::Timestamp::UNIX_EPOCH,
        ),
    ))
    .unwrap();
    assert_eq!(
        http.asked()[0].0,
        "https://api.github.com/repos/o/vault/milestones?state=open&per_page=30"
    );
    assert_eq!(header.milestones.len(), 1);
    assert_eq!(header.milestones[0].repository, "o/vault");
    assert_eq!(header.milestones[0].visibility, Visibility::Private);
}

#[test]
fn a_gitlab_owner_reads_its_groups_milestones_where_milestones_group_asks_and_on_its_api() {
    let options = SourceOptions {
        owner: Some("o".to_owned()),
        milestones: Some(crate::Milestones {
            group: Some(true),
            ..crate::Milestones::default()
        }),
        ..SourceOptions::default()
    };
    let owned = Owned::new(Forge::GitLab, ("o", None), &options, (None, 0));
    let queue = Scoped::new((Forge::GitLab, "o"), &options, None, (String::new(), owned));
    assert_eq!(queue.milestone_groups(), Some("o"));
    assert_eq!(scoped(Forge::GitLab, false).milestone_groups(), None);
    let http = ScriptedHttp::new(vec![answer(200, &json!([]))]);
    let glob = herald_core::Glob::new("v2.*").unwrap();
    let group = herald_core::Headed {
        source: 0,
        path: "o/sub".to_owned(),
        visibility: Visibility::Internal,
        picked: false,
        group: true,
    };
    let heading = herald_core::HeaderRead {
        header: true,
        issues: false,
    };
    let header = pollster::block_on(queue.milestoned(
        &http,
        (&group, &glob),
        (heading, jiff::Timestamp::UNIX_EPOCH),
    ))
    .unwrap();
    assert_eq!(
        http.asked()[0].0,
        "https://gitlab.com/api/v4/groups/o%2Fsub/milestones?state=active&per_page=30"
    );
    assert_eq!(header, herald_core::Header::default());
}

#[test]
fn an_owner_s_member_reads_its_own_base_branch() {
    let queue = scoped(Forge::GitHub, true);
    let runs = json!({ "total_count": 1, "check_runs": [
        { "name": "test", "status": "completed", "conclusion": "failure" },
    ] });
    let http = ScriptedHttp::new(vec![
        answer(200, &runs),
        answer(200, &json!({ "state": "pending", "statuses": [] })),
    ]);
    let found = pollster::block_on(queue.based(&http, ("o/vault", "main"), None)).unwrap();
    assert_eq!(
        http.asked()[0].0,
        "https://api.github.com/repos/o/vault/commits/main/check-runs?per_page=100"
    );
    assert_eq!(
        found.read,
        herald_core::BaseRead::Checked(Checks::Failed(vec!["test".to_owned()]))
    );
}

#[test]
fn an_owner_s_renamed_file_on_graphql_has_its_old_path_read_from_its_member_at_most_most_pulls() {
    let scoped = scoped(Forge::GitHub, true);
    let members = members();
    let node = |number: u64| {
        json!({ "number": number, "title": "read", "url": "https://github.com/o/app/pull/1",
            "isDraft": false, "createdAt": "2026-11-18T10:00:00Z",
            "updatedAt": "2026-11-18T11:00:00Z",
            "files": { "totalCount": 1, "nodes": [{ "path": "b.rs", "changeType": "RENAMED" }] } })
    };
    let http = ScriptedHttp::new(vec![
        answer(200, &searched(2, &[found(1, "o/app"), found(2, "o/vault")])),
        answer(
            200,
            &json!({ "data": {
                "r0": { "visibility": "PUBLIC", "p0": node(1) },
                "r1": { "visibility": "PRIVATE", "p0": node(2) }
            } }),
        ),
        answer(
            200,
            &json!([{ "filename": "b.rs", "previous_filename": "a.rs", "status": "renamed" }]),
        ),
    ]);
    let most = Most {
        pulls: 1,
        ..Most::default()
    };
    let pulls = opened(&scoped, &http, asked(Owner::Organization, &members, most));
    assert_eq!(
        urls(&http).pop().unwrap(),
        "https://api.github.com/repos/o/app/pulls/1/files?per_page=100"
    );
    let read: Vec<(u64, Vec<&str>, bool)> = pulls
        .iter()
        .map(|pull| {
            let files = pull.files.as_ref().unwrap();
            (
                pull.number,
                files.paths.iter().map(String::as_str).collect(),
                files.whole,
            )
        })
        .collect();
    assert_eq!(
        read,
        [(1, vec!["a.rs", "b.rs"], true), (2, vec!["b.rs"], false)]
    );
}
