use herald_core::Visibility;
use herald_core::{Checks, Review};
use herald_testing::ScriptedHttp;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::*;
use crate::{SourceOptions, Token};

fn answer(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string().into_bytes())
}

/// The one pull request `forge` lists with `fields`, at 10:00 and changed at
/// 11:00, as a reconcile reads it where its source knows `known` of who may
/// see its repository, and who the listing says may.
pub(super) fn row(
    forge: Forge,
    fields: &Value,
    known: Option<Visibility>,
) -> (Pull, Option<Visibility>) {
    let mut listed = match forge {
        Forge::GitLab => json!({
            "iid": 3, "title": "Add feature", "state": "opened",
            "web_url": "https://gitlab.com/g/p/-/merge_requests/3"
        }),
        Forge::GitHub | Forge::Forgejo => json!({
            "number": 5, "title": "Fix", "state": "open",
            "html_url": "https://codeberg.org/o/r/pulls/5"
        }),
    };
    listed["created_at"] = json!("2026-11-18T10:00:00Z");
    listed["updated_at"] = json!("2026-11-18T11:00:00Z");
    for (key, value) in fields.as_object().unwrap() {
        listed[key] = value.clone();
    }
    let origin = origin(forge);
    let opened = Opened {
        origin: &origin,
        token: None,
        project: "r",
        graphql: "https://api.github.com/graphql",
        visibility: known,
        most_open: PAGE,
        most_pulls: 0,
        stated: false,
        files: false,
        queue: false,
    };
    let http = ScriptedHttp::new(vec![answer(200, &json!([listed])), answer(200, &json!([]))]);
    let relisted = pollster::block_on(opened.relisted(&http as &dyn DynHttp, &[])).unwrap();
    let Relisted::Listed {
        mut pulls,
        visibility,
        ..
    } = relisted
    else {
        panic!("{relisted:?}");
    };
    (pulls.remove(0), visibility)
}

fn origin(forge: Forge) -> Origin {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        ..SourceOptions::default()
    };
    Origin::new(forge, &options, "o/r")
}

fn listed(
    forge: Forge,
    tokened: bool,
    (most_open, most_pulls): (usize, usize),
    answers: Vec<Response>,
) -> (Result<Vec<Pull>, Unpolled>, Vec<String>) {
    let origin = origin(forge);
    let token = Token::Named(Secret::named("TOKEN", "t"));
    let opened = Opened {
        origin: &origin,
        token: tokened.then_some(&token),
        project: "r",
        graphql: "https://api.github.com/graphql",
        visibility: Some(Visibility::Public),
        most_open,
        most_pulls,
        stated: false,
        files: false,
        queue: false,
    };
    let http = ScriptedHttp::new(answers);
    let erased = &http as &dyn DynHttp;
    let pulls = pollster::block_on(opened.pulls(&erased));
    let asked = http.asked().into_iter().map(|(url, _)| url).collect();
    (pulls, asked)
}

fn numbers(pulls: Result<Vec<Pull>, Unpolled>) -> Vec<u64> {
    pulls.unwrap().iter().map(|pull| pull.number).collect()
}

const LISTED: (usize, usize) = (MOST_OPEN, 0);

fn github_page(numbers: std::ops::Range<u64>, next: Option<&str>) -> Value {
    let nodes: Vec<Value> = numbers
        .map(|number| {
            json!({
                "number": number, "title": "t", "url": "https://github.com/o/r/pull/1",
                "isDraft": false, "createdAt": "2026-11-18T10:00:00Z",
                "updatedAt": "2026-11-18T11:00:00Z"
            })
        })
        .collect();
    json!({ "data": { "repository": { "visibility": "PUBLIC", "pullRequests": {
        "pageInfo": { "hasNextPage": next.is_some(), "endCursor": next },
        "nodes": nodes
    } } } })
}

fn rest_page(numbers: std::ops::Range<u64>, forge: Forge) -> Value {
    let rows: Vec<Value> = numbers
        .map(|number| match forge {
            Forge::GitLab => json!({
                "iid": number, "title": "t", "state": "opened", "web_url": "https://gitlab.com/o/r/-/merge_requests/1",
                "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z"
            }),
            Forge::GitHub | Forge::Forgejo => json!({
                "number": number, "title": "t", "state": "open", "html_url": "https://codeberg.org/o/r/pulls/1",
                "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z"
            }),
        })
        .collect();
    Value::from(rows)
}

#[test]
fn github_pages_through_its_cursor_until_no_page_follows() {
    let (pulls, asked) = listed(
        Forge::GitHub,
        true,
        (MOST_OPEN, MOST_PULLS),
        vec![
            answer(200, &github_page(1..3, Some("c1"))),
            answer(200, &github_page(3..4, None)),
        ],
    );
    assert_eq!(numbers(pulls), [1, 2, 3]);
    assert_eq!(asked, ["https://api.github.com/graphql"; 2]);
}

#[test]
fn a_listing_stops_at_its_most_and_asks_no_page_past_it() {
    let (pulls, asked) = listed(
        Forge::GitHub,
        true,
        (2, MOST_PULLS),
        vec![answer(200, &github_page(1..4, Some("c1")))],
    );
    assert_eq!(numbers(pulls), [1, 2]);
    assert_eq!(asked.len(), 1);
    let (pulls, asked) = listed(
        Forge::GitHub,
        true,
        (PAGE + 1, MOST_PULLS),
        vec![
            answer(200, &github_page(1..3, Some("c1"))),
            answer(200, &github_page(3..5, Some("c2"))),
        ],
    );
    assert_eq!(numbers(pulls), [1, 2, 3, 4]);
    assert_eq!(asked.len(), 2);
}

#[test]
fn gitlab_pages_while_each_page_is_full() {
    let full = PAGE as u64;
    let (pulls, asked) = listed(
        Forge::GitLab,
        false,
        (MOST_OPEN, MOST_PULLS),
        vec![
            answer(200, &rest_page(1..full + 1, Forge::GitLab)),
            answer(200, &rest_page(full + 1..full + 3, Forge::GitLab)),
        ],
    );
    assert_eq!(pulls.unwrap().len(), PAGE + 2);
    assert_eq!(
        asked,
        [
            "https://gitlab.com/api/v4/projects/o%2Fr/merge_requests?state=opened&order_by=updated_at&sort=desc&per_page=100&page=1",
            "https://gitlab.com/api/v4/projects/o%2Fr/merge_requests?state=opened&order_by=updated_at&sort=desc&per_page=100&page=2",
        ]
    );
}

#[test]
fn forgejo_pages_until_a_page_is_empty() {
    let (pulls, asked) = listed(
        Forge::Forgejo,
        true,
        LISTED,
        vec![
            answer(200, &rest_page(1..3, Forge::Forgejo)),
            answer(200, &rest_page(3..3, Forge::Forgejo)),
        ],
    );
    assert_eq!(numbers(pulls), [1, 2]);
    assert_eq!(asked.len(), 2);
    assert!(asked[0].ends_with("/repos/o/r/pulls?state=open&sort=recentupdate&limit=100&page=1"));
    assert!(asked[1].ends_with("&page=2"));
}

#[test]
fn a_page_that_fails_or_does_not_read_fails_the_listing() {
    let (refused, _) = listed(Forge::GitLab, false, LISTED, vec![answer(403, &json!({}))]);
    assert!(matches!(
        refused,
        Err(Unpolled::Answered { status: 403, .. })
    ));
    let (unread, _) = listed(Forge::GitLab, false, LISTED, vec![answer(200, &json!({}))]);
    assert!(matches!(unread, Err(Unpolled::Unreadable(_))));
    let (unreached, _) = listed(Forge::Forgejo, false, LISTED, Vec::new());
    assert!(matches!(unreached, Err(Unpolled::Unreachable(_))));
}

fn headed(numbers: std::ops::Range<u64>) -> Value {
    let rows: Vec<Value> = numbers
        .map(|number| {
            json!({
                "number": number, "title": "t", "state": "open", "html_url": "https://github.com/o/r/pull/1",
                "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
                "requested_reviewers": [ { "login": "bob" } ],
                "head": { "ref": "fix", "sha": format!("s{number}") }
            })
        })
        .collect();
    Value::from(rows)
}

#[test]
fn github_without_a_token_lists_by_rest_and_reads_each_in_full_up_to_its_most() {
    let (pulls, asked) = listed(
        Forge::GitHub,
        false,
        (MOST_OPEN, 1),
        vec![
            answer(200, &headed(1..3)),
            answer(
                200,
                &json!([ { "id": 1, "user": { "login": "bob" }, "state": "APPROVED", "author_association": "MEMBER" } ]),
            ),
            answer(
                200,
                &json!({ "check_runs": [ { "name": "test", "status": "completed", "conclusion": "success" } ] }),
            ),
        ],
    );
    let pulls = pulls.unwrap();
    assert_eq!(
        asked,
        [
            "https://api.github.com/repos/o/r/pulls?state=open&sort=updated&direction=desc&per_page=100&page=1",
            "https://api.github.com/repos/o/r/pulls/1/reviews?per_page=100",
            "https://api.github.com/repos/o/r/commits/s1/check-runs?per_page=100",
        ]
    );
    let first = pulls.first().unwrap();
    assert_eq!(
        (first.review, first.checks.clone(), first.unread),
        (Review::Approved, Checks::Passed, false)
    );
    let second = pulls.get(1).unwrap();
    assert_eq!(
        (second.review, second.checks.clone(), second.unread),
        (Review::Requested, Checks::Absent, true)
    );
}

#[test]
fn forgejo_reads_each_in_full_and_one_with_no_head_reads_no_checks() {
    let (pulls, asked) = listed(
        Forge::Forgejo,
        false,
        (MOST_OPEN, MOST_PULLS),
        vec![
            answer(200, &rest_page(1..2, Forge::Forgejo)),
            answer(200, &json!([])),
            answer(200, &json!([])),
        ],
    );
    assert_eq!(numbers(pulls), [1]);
    assert_eq!(
        asked,
        [
            "https://codeberg.org/api/v1/repos/o/r/pulls?state=open&sort=recentupdate&limit=100&page=1",
            "https://codeberg.org/api/v1/repos/o/r/pulls?state=open&sort=recentupdate&limit=100&page=2",
            "https://codeberg.org/api/v1/repos/o/r/pulls/1/reviews?limit=100",
        ]
    );
}

#[test]
fn a_detail_that_fails_or_does_not_read_fails_the_listing() {
    for answers in [
        vec![answer(200, &headed(1..2)), answer(404, &json!({}))],
        vec![answer(200, &headed(1..2)), answer(200, &json!({}))],
        vec![
            answer(200, &headed(1..2)),
            answer(200, &json!([])),
            answer(200, &json!("runs")),
        ],
    ] {
        let (failed, _) = listed(Forge::GitHub, false, (MOST_OPEN, MOST_PULLS), answers);
        assert!(matches!(
            failed,
            Err(Unpolled::Unreadable(_) | Unpolled::Answered { status: 404, .. })
        ));
    }
}

#[test]
fn each_forge_and_credential_reads_by_its_path_at_its_cost() {
    assert_eq!(ReadPath::of(Forge::GitHub, true), ReadPath::Graphql);
    assert_eq!(ReadPath::of(Forge::GitHub, false), ReadPath::Detailed);
    assert_eq!(ReadPath::of(Forge::GitLab, true), ReadPath::Listing);
    assert_eq!(ReadPath::of(Forge::GitLab, false), ReadPath::Listing);
    assert_eq!(ReadPath::of(Forge::Forgejo, true), ReadPath::Detailed);
    assert_eq!(ReadPath::of(Forge::Forgejo, false), ReadPath::Detailed);
    let names: Vec<&str> = [ReadPath::Graphql, ReadPath::Listing, ReadPath::Detailed]
        .into_iter()
        .map(ReadPath::name)
        .collect();
    assert_eq!(names, ["graphql", "listing", "rest"]);
    assert_eq!(ReadPath::Graphql.most_requests(MOST_OPEN, MOST_PULLS), 5);
    assert_eq!(ReadPath::Listing.most_requests(101, MOST_PULLS), 2);
    assert_eq!(ReadPath::Detailed.most_requests(MOST_OPEN, MOST_PULLS), 205);
    assert_eq!(ReadPath::Detailed.most_requests(50, MOST_PULLS), 101);
    assert_eq!(ReadPath::Detailed.most_requests(100, 100), 201);
}

#[test]
fn a_cost_names_its_path_requests_and_whether_it_reads_mergeability() {
    let most = herald_kinds::Most::default();
    let costs: Vec<(&str, usize, bool, bool)> = [
        (Forge::GitHub, true),
        (Forge::GitHub, false),
        (Forge::GitLab, false),
        (Forge::Forgejo, true),
    ]
    .into_iter()
    .map(|(forge, tokened)| {
        let cost = cost(forge, tokened, most);
        (cost.path, cost.requests, cost.detailed, cost.mergeability)
    })
    .collect();
    assert_eq!(
        costs,
        [
            ("graphql", 5, false, true),
            ("rest", 205, true, false),
            ("listing", 5, false, true),
            ("rest", 205, true, true)
        ]
    );
}

#[test]
fn a_queued_repository_reads_its_pulls_through_its_own_path_at_its_most() {
    let queued = Queued {
        origin: origin(Forge::GitHub),
        token: Some(Token::Named(Secret::named("TOKEN", "t"))),
        project: "r".to_owned(),
        graphql: "https://api.github.com/operated/graphql".to_owned(),
    };
    let http = ScriptedHttp::new(vec![answer(200, &github_page(1..3, None))]);
    let pulls = pollster::block_on(herald_kinds::Queue::opened(
        &queued,
        &http,
        Asked {
            most: herald_kinds::Most { open: 1, pulls: 0 },
            ..Asked::default()
        },
    ));
    assert_eq!(numbers(pulls), [1]);
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(asked, ["https://api.github.com/operated/graphql"]);
    assert!(!herald_kinds::Queue::scoped(&queued));
    assert_eq!(herald_kinds::Queue::milestone_groups(&queued), None);
}

/// The visibility each row of a live listing of `forge` read with or
/// without a token, as `stated` asks, where the listing states `named`.
fn stated_rows(forge: Forge, tokened: bool, stated: bool, named: &str) -> Vec<Visibility> {
    let queued = Queued {
        origin: origin(forge),
        token: tokened.then(|| Token::Named(Secret::named("TOKEN", "t"))),
        project: "r".to_owned(),
        graphql: "https://api.github.com/graphql".to_owned(),
    };
    let state = if forge == Forge::GitLab {
        "opened"
    } else {
        "open"
    };
    let row = json!({
        "number": 1, "title": "t", "state": state, "html_url": "https://codeberg.org/o/r/pulls/1",
        "iid": 1, "web_url": "https://gitlab.com/o/r/-/merge_requests/1",
        "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
        "base": { "ref": "main", "repo": { "id": 42, "visibility": named } }
    });
    let http = ScriptedHttp::new(vec![
        answer(200, &json!([row])),
        answer(200, &json!([])),
        answer(200, &json!([])),
    ]);
    let asked = Asked {
        most: herald_kinds::Most { open: 1, pulls: 0 },
        scope: None,
        stated,
        files: false,
        queue: false,
    };
    pollster::block_on(herald_kinds::Queue::opened(&queued, &http, asked))
        .unwrap()
        .iter()
        .map(|pull| pull.visibility)
        .collect()
}

#[test]
fn a_tokenless_rest_listing_s_stated_visibility_is_taken_only_where_the_view_says() {
    for forge in [Forge::GitHub, Forge::Forgejo] {
        assert_eq!(
            stated_rows(forge, false, false, "public"),
            [Visibility::Private]
        );
        assert_eq!(
            stated_rows(forge, false, true, "public"),
            [Visibility::Public]
        );
        assert_eq!(
            stated_rows(forge, false, true, "internal"),
            [Visibility::Internal]
        );
    }
    assert_eq!(
        stated_rows(Forge::Forgejo, true, true, "public"),
        [Visibility::Private]
    );
    assert_eq!(
        stated_rows(Forge::GitLab, false, true, "public"),
        [Visibility::Private]
    );
}

#[test]
fn a_kept_listing_never_takes_the_stated_visibility_for_its_rows() {
    let queued = Queued {
        origin: origin(Forge::GitHub),
        token: None,
        project: "r".to_owned(),
        graphql: "https://api.github.com/graphql".to_owned(),
    };
    let row = json!({
        "number": 1, "title": "t", "state": "open", "html_url": "https://github.com/o/r/pull/1",
        "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
        "base": { "ref": "main", "repo": { "id": 42, "visibility": "public" } }
    });
    let http = ScriptedHttp::new(vec![answer(200, &json!([row]))]);
    let asked = Asked {
        stated: true,
        ..Asked::default()
    };
    let relisted =
        pollster::block_on(herald_kinds::Queue::listed(&queued, &http, asked, &[])).unwrap();
    let herald_kinds::Relisted::Listed {
        pulls, visibility, ..
    } = relisted
    else {
        panic!("{relisted:?}");
    };
    assert_eq!(visibility, Some(Visibility::Public));
    assert_eq!(pulls.first().unwrap().visibility, Visibility::Private);
}

#[test]
fn a_failed_listing_names_what_it_read_on_each_forge_and_path() {
    let named = |forge, tokened| {
        let (failed, _) = listed(forge, tokened, LISTED, vec![answer(500, &json!({}))]);
        match failed {
            Err(Unpolled::Answered {
                status: 500,
                reason,
            }) => reason,
            other => panic!("{other:?}"),
        }
    };
    assert!(named(Forge::GitHub, true).starts_with(github::WHAT));
    assert!(named(Forge::GitHub, false).starts_with(listing::GITHUB));
    assert!(named(Forge::GitLab, false).starts_with(gitlab::WHAT));
    assert!(named(Forge::Forgejo, true).starts_with(listing::FORGEJO));
}

#[test]
fn github_without_a_token_pages_while_each_page_is_full() {
    let (pulls, asked) = listed(
        Forge::GitHub,
        false,
        LISTED,
        vec![answer(200, &headed(0..100)), answer(200, &headed(100..101))],
    );
    assert_eq!(pulls.unwrap().len(), 101);
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_pull_request_with_a_reviewer_asked_and_no_review_given_waits_on_review() {
    let (pulls, _) = listed(
        Forge::GitHub,
        false,
        (MOST_OPEN, 1),
        vec![
            answer(200, &headed(1..2)),
            answer(200, &json!([])),
            answer(200, &json!({ "check_runs": [] })),
        ],
    );
    assert_eq!(pulls.unwrap()[0].review, Review::Requested);
}

#[test]
fn a_kept_listing_never_takes_the_visibility_a_tokenless_listing_states() {
    let queued = Queued {
        origin: origin(Forge::GitHub),
        token: None,
        project: "r".to_owned(),
        graphql: "https://api.github.com/graphql".to_owned(),
    };
    assert!(!herald_kinds::Queue::scoped(&queued));
    let row = json!({
        "number": 1, "title": "t", "state": "open", "html_url": "https://github.com/o/r/pull/1",
        "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
        "base": { "ref": "main", "repo": { "id": 42, "visibility": "public" } }
    });
    let http = ScriptedHttp::new(vec![answer(200, &json!([row]))]);
    let asked = Asked {
        most: herald_kinds::Most { open: 1, pulls: 0 },
        scope: None,
        stated: true,
        files: false,
        queue: false,
    };
    let listed =
        pollster::block_on(herald_kinds::Queue::listed(&queued, &http, asked, &[])).unwrap();
    let herald_kinds::Relisted::Listed { pulls, .. } = listed else {
        panic!("{listed:?}");
    };
    assert_eq!(
        pulls.iter().map(|pull| pull.visibility).collect::<Vec<_>>(),
        [Visibility::Private]
    );
}

/// The pull requests a listing of `forge` reads predicting conflicts, at
/// most one read in full, and the requests it asked.
fn predicting(forge: Forge, tokened: bool, answers: Vec<Response>) -> (Vec<Pull>, Vec<String>) {
    let (pulls, http) = predicted(forge, tokened, answers);
    let asked = http.asked().into_iter().map(|(url, _)| url).collect();
    (pulls.unwrap(), asked)
}

/// What a listing of `forge` reads predicting conflicts, at most one read
/// in full, and what it asked.
fn predicted(
    forge: Forge,
    tokened: bool,
    answers: Vec<Response>,
) -> (Result<Vec<Pull>, Unpolled>, ScriptedHttp) {
    let origin = origin(forge);
    let token = Token::Named(Secret::named("TOKEN", "t"));
    let opened = Opened {
        origin: &origin,
        token: tokened.then_some(&token),
        project: "r",
        graphql: "https://api.github.com/graphql",
        visibility: Some(Visibility::Public),
        most_open: MOST_OPEN,
        most_pulls: 1,
        stated: false,
        files: true,
        queue: false,
    };
    let http = ScriptedHttp::new(answers);
    let pulls = pollster::block_on(opened.pulls(&http as &dyn DynHttp));
    (pulls, http)
}

#[test]
fn predicting_conflicts_reads_each_pull_request_s_changed_paths_and_branch_up_to_its_most() {
    let rows = json!([
        { "number": 1, "title": "t", "state": "open", "html_url": "https://codeberg.org/o/r/pulls/1",
          "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
          "base": { "ref": "main" }, "milestone": { "title": "v2.0" } },
        { "number": 2, "title": "t", "state": "open", "html_url": "https://codeberg.org/o/r/pulls/2",
          "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z" }
    ]);
    let (pulls, asked) = predicting(
        Forge::Forgejo,
        false,
        vec![
            answer(200, &rows),
            answer(200, &json!([])),
            answer(200, &json!([])),
            answer(200, &json!([{ "filename": "a.rs", "status": "modified" }])),
        ],
    );
    assert_eq!(
        asked.last().unwrap(),
        "https://codeberg.org/api/v1/repos/o/r/pulls/1/files?limit=100"
    );
    let first = pulls.first().unwrap();
    assert_eq!(first.base.as_deref(), Some("main"));
    assert_eq!(first.milestone.as_deref(), Some("v2.0"));
    assert_eq!(pulls.get(1).unwrap().milestone, None);
    assert_eq!(first.files.as_ref().map(|files| files.paths.len()), Some(1));
    assert_eq!(pulls.get(1).unwrap().files, None);
    let requests = json!([
        { "iid": 1, "title": "t", "state": "opened", "web_url": "https://gitlab.com/o/r/-/merge_requests/1",
          "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z",
          "target_branch": "main", "source_branch": "fix", "milestone": { "title": "v2.0" } },
        { "iid": 2, "title": "t", "state": "opened", "web_url": "https://gitlab.com/o/r/-/merge_requests/2",
          "created_at": "2026-11-18T10:00:00Z", "updated_at": "2026-11-18T11:00:00Z" }
    ]);
    let (pulls, asked) = predicting(
        Forge::GitLab,
        true,
        vec![
            answer(200, &requests),
            answer(200, &json!([{ "new_path": "a.rs", "old_path": "a.rs" }])),
        ],
    );
    assert_eq!(
        asked.last().unwrap(),
        "https://gitlab.com/api/v4/projects/o%2Fr/merge_requests/1/diffs?per_page=100"
    );
    assert_eq!(pulls.first().unwrap().base.as_deref(), Some("main"));
    assert_eq!(pulls.first().unwrap().head_branch.as_deref(), Some("fix"));
    assert_eq!(pulls.first().unwrap().milestone.as_deref(), Some("v2.0"));
    assert_eq!(pulls.get(1).unwrap().milestone, None);
    assert!(pulls.first().unwrap().files.is_some());
    assert_eq!(pulls.get(1).unwrap().files, None);
    let (_, asked) = predicting(
        Forge::GitHub,
        true,
        vec![answer(200, &github_page(1..2, None))],
    );
    assert_eq!(asked.len(), 1);
}

#[test]
fn reading_changed_paths_costs_a_request_a_pull_request_read_in_full_but_on_graphql() {
    let most = herald_kinds::Most {
        open: 300,
        pulls: 20,
    };
    assert_eq!(cost(Forge::GitHub, true, most).files, 0);
    assert_eq!(cost(Forge::GitHub, false, most).files, 20);
    assert_eq!(cost(Forge::GitLab, true, most).files, 20);
    let few = herald_kinds::Most { open: 5, pulls: 20 };
    assert_eq!(cost(Forge::Forgejo, true, few).files, 5);
}

/// The paths a queued repository on `forge` behind the API base `api`
/// reads pull request 7 to change from `answer`, and the address it asked.
fn changed_at(
    forge: Forge,
    api: &str,
    answer: Response,
) -> (Result<herald_core::Changed, Unpolled>, Vec<String>) {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        api: Some(api.to_owned()),
        ..SourceOptions::default()
    };
    let queued = Queued {
        origin: Origin::new(forge, &options, "o/r"),
        token: Some(Token::Named(Secret::named("TOKEN", "t"))),
        project: "r".to_owned(),
        graphql: "https://ghe.example/api/graphql".to_owned(),
    };
    let http = ScriptedHttp::new(vec![answer]);
    let changed = pollster::block_on(herald_kinds::Queue::changed(&queued, &http, ("o/r", 7)));
    let asked = http.asked().into_iter().map(|(url, _)| url).collect();
    (changed, asked)
}

#[test]
fn a_delivered_pull_request_s_changed_paths_are_read_once_through_the_configured_api_base() {
    let hub = json!([
        {"filename": "web/a.ts", "status": "modified"},
        {"filename": "docs/b.md", "previous_filename": "b.md", "status": "renamed"}
    ]);
    let lab = json!([
        {"new_path": "web/a.ts", "old_path": "web/a.ts"},
        {"new_path": "docs/b.md", "old_path": "b.md", "renamed_file": true}
    ]);
    for (forge, api, wanted) in [
        (
            Forge::GitHub,
            "https://ghe.example/api/v3",
            "https://ghe.example/api/v3/repos/o/r/pulls/7/files?per_page=100",
        ),
        (
            Forge::GitLab,
            "https://gitlab.example/api/v4",
            "https://gitlab.example/api/v4/projects/o%2Fr/merge_requests/7/diffs?per_page=100",
        ),
        (
            Forge::Forgejo,
            "https://git.example/api/v1",
            "https://git.example/api/v1/repos/o/r/pulls/7/files?limit=100",
        ),
    ] {
        let few = if forge == Forge::GitLab { &lab } else { &hub };
        let (changed, asked) = changed_at(forge, api, answer(200, few));
        let changed = changed.unwrap();
        assert_eq!(asked, [wanted], "{forge:?}");
        assert!(changed.whole, "{forge:?}");
        assert_eq!(
            changed.paths.into_iter().collect::<Vec<_>>(),
            ["b.md", "docs/b.md", "web/a.ts"],
            "{forge:?}"
        );
    }
    let full: Vec<Value> = (0..PAGE)
        .map(|index| json!({"filename": format!("f{index}"), "status": "added"}))
        .collect();
    let (changed, _) = changed_at(
        Forge::GitHub,
        "https://ghe.example/api/v3",
        answer(200, &json!(full)),
    );
    assert!(!changed.unwrap().whole);
    let (failed, _) = changed_at(
        Forge::GitHub,
        "https://ghe.example/api/v3",
        answer(404, &json!({})),
    );
    assert!(failed.is_err());
}

#[test]
fn a_queued_repository_reads_its_codeowners_and_looks_names_up_through_the_configured_api_base() {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        api: Some("https://gitlab.example/api/v4".to_owned()),
        ..SourceOptions::default()
    };
    let queued = Queued {
        origin: Origin::new(Forge::GitLab, &options, "o/r"),
        token: Some(Token::Named(Secret::named("TOKEN", "t"))),
        project: "r".to_owned(),
        graphql: String::new(),
    };
    assert_eq!(herald_kinds::Queue::repository(&queued), Some("o/r"));
    let codeowning = herald_kinds::Codeowning {
        paths: vec![".gitlab/CODEOWNERS".to_owned()],
        reference: herald_core::CodeownersRef::Base,
        most: 1024,
        most_areas: 200,
    };
    let http = ScriptedHttp::new(vec![
        Response::new(200, Headers::new(), b"* @web\n".to_vec()),
        answer(200, &json!([{ "id": 1 }])),
    ]);
    let found = pollster::block_on(herald_kinds::Queue::codeowners(
        &queued,
        &http,
        ("o/r", Some("main")),
        (&codeowning, None),
    ))
    .unwrap()
    .unwrap();
    assert_eq!(found.path, ".gitlab/CODEOWNERS");
    let kind = pollster::block_on(herald_kinds::Queue::named(&queued, &http, "@web"));
    assert_eq!(kind, Ok(herald_core::AreaKind::Person));
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(
        asked,
        [
            "https://gitlab.example/api/v4/projects/o%2Fr/repository/files/.gitlab%2FCODEOWNERS/raw?ref=main",
            "https://gitlab.example/api/v4/users?username=web"
        ]
    );
}

#[test]
fn a_cost_names_how_each_forge_reads_the_merge_queue() {
    let most = herald_kinds::Most::default();
    let reads: Vec<herald_kinds::QueueRead> = [
        (Forge::GitHub, true),
        (Forge::GitHub, false),
        (Forge::GitLab, false),
        (Forge::Forgejo, true),
    ]
    .into_iter()
    .map(|(forge, tokened)| cost(forge, tokened, most).queue)
    .collect();
    assert_eq!(
        reads,
        [
            herald_kinds::QueueRead::WithEach,
            herald_kinds::QueueRead::Unread(UNTOKENED),
            herald_kinds::QueueRead::Requests(1),
            herald_kinds::QueueRead::Unread(UNQUEUED),
        ]
    );
}

/// The pull requests a listing of `forge` reads with each one's merge
/// queue entry, each request's URL it asked, and each body it posted.
fn queued(forge: Forge, answers: Vec<Response>) -> (Vec<Pull>, Vec<String>, Vec<Value>) {
    let origin = origin(forge);
    let token = Token::Named(Secret::named("TOKEN", "t"));
    let opened = Opened {
        origin: &origin,
        token: Some(&token),
        project: "r",
        graphql: "https://api.github.com/graphql",
        visibility: Some(Visibility::Public),
        most_open: MOST_OPEN,
        most_pulls: 0,
        stated: false,
        files: false,
        queue: true,
    };
    let http = ScriptedHttp::new(answers);
    let pulls = pollster::block_on(opened.pulls(&http as &dyn DynHttp)).unwrap();
    let asked = http.asked().into_iter().map(|(url, _)| url).collect();
    (pulls, asked, http.bodies())
}

#[test]
fn a_view_reading_the_queue_reads_github_s_entries_in_its_query_and_gitlab_s_trains_after_its_listing()
 {
    let (pulls, asked, bodies) = queued(Forge::GitHub, vec![answer(200, &github_page(1..3, None))]);
    assert_eq!((pulls.len(), asked.len()), (2, 1));
    assert!(
        bodies[0]["query"]
            .as_str()
            .unwrap()
            .contains("mergeQueueEntry")
    );
    let trains = json!([{ "merge_request": { "iid": 2 }, "status": "fresh",
        "target_branch": "main", "created_at": "2026-11-18T10:00:00Z" }]);
    let (pulls, asked, _) = queued(
        Forge::GitLab,
        vec![
            answer(200, &rest_page(1..3, Forge::GitLab)),
            answer(200, &trains),
        ],
    );
    let entries: Vec<Option<herald_core::QueueState>> = pulls
        .iter()
        .map(|pull| pull.queue.as_ref().map(|entry| entry.state))
        .collect();
    assert_eq!(entries, [None, Some(herald_core::QueueState::Checking)]);
    assert!(asked[1].ends_with("/merge_trains?scope=active&sort=asc&per_page=100"));
    let (pulls, asked, _) = queued(Forge::GitLab, vec![answer(200, &json!([]))]);
    assert_eq!((pulls.len(), asked.len()), (0, 1));
}

/// A GraphQL page of the pull requests `files` names, each changing its
/// one path in the way it names.
fn changing_page(files: &[(u64, &str, &str)]) -> Value {
    let nodes: Vec<Value> = files
        .iter()
        .map(|(number, path, change)| {
            json!({
                "number": number, "title": "t", "url": "https://github.com/o/r/pull/1",
                "isDraft": false, "createdAt": "2026-11-18T10:00:00Z",
                "updatedAt": "2026-11-18T11:00:00Z",
                "files": { "totalCount": 1, "nodes": [{ "path": path, "changeType": change }] }
            })
        })
        .collect();
    json!({ "data": { "repository": { "visibility": "PUBLIC", "pullRequests": {
        "pageInfo": { "hasNextPage": false, "endCursor": null },
        "nodes": nodes
    } } } })
}

fn paths(pull: &Pull) -> (Vec<&str>, bool) {
    let files = pull.files.as_ref().unwrap();
    (
        files.paths.iter().map(String::as_str).collect(),
        files.whole,
    )
}

#[test]
fn a_renamed_file_on_graphql_has_its_old_path_read_over_rest_at_most_most_pulls_a_round() {
    let mut page = changing_page(&[
        (1, "b.rs", "RENAMED"),
        (2, "c.rs", "MODIFIED"),
        (3, "d.rs", "RENAMED"),
    ]);
    page["data"]["repository"]["pullRequests"]["nodes"][0]["files"]["totalCount"] = json!(2);
    let renamed = json!([
        { "filename": "b.rs", "previous_filename": "a.rs", "status": "renamed" },
        { "filename": "e.rs", "status": "added" }
    ]);
    let (pulls, asked) = predicting(
        Forge::GitHub,
        true,
        vec![answer(200, &page), answer(200, &renamed)],
    );
    assert_eq!(
        asked,
        [
            "https://api.github.com/graphql",
            "https://api.github.com/repos/o/r/pulls/1/files?per_page=100",
        ]
    );
    let read: Vec<(Vec<&str>, bool)> = pulls.iter().map(paths).collect();
    assert_eq!(
        read,
        [
            (vec!["a.rs", "b.rs", "e.rs"], true),
            (vec!["c.rs"], true),
            (vec!["d.rs"], false),
        ]
    );
}

#[test]
fn no_renamed_file_on_graphql_costs_no_request_more() {
    let page = changing_page(&[(1, "c.rs", "MODIFIED"), (2, "d.rs", "ADDED")]);
    let (pulls, asked) = predicting(Forge::GitHub, true, vec![answer(200, &page)]);
    assert_eq!(asked, ["https://api.github.com/graphql"]);
    assert_eq!(paths(&pulls[0]), (vec!["c.rs"], true));
}

#[test]
fn a_refused_read_of_a_renamed_file_s_old_path_fails_the_listing() {
    let page = changing_page(&[(1, "b.rs", "RENAMED")]);
    let (read, http) = predicted(Forge::GitHub, true, vec![answer(200, &page)]);
    assert!(matches!(read, Err(Unpolled::Unreachable(_))), "{read:?}");
    assert_eq!(http.asked().len(), 2);
}

#[test]
fn renamed_files_cost_a_request_a_pull_request_on_graphql_and_none_elsewhere() {
    let most = herald_kinds::Most {
        open: 300,
        pulls: 20,
    };
    assert_eq!(cost(Forge::GitHub, true, most).renames, 20);
    assert_eq!(cost(Forge::GitHub, false, most).renames, 0);
    assert_eq!(cost(Forge::GitLab, true, most).renames, 0);
    let few = herald_kinds::Most { open: 5, pulls: 20 };
    assert_eq!(cost(Forge::GitHub, true, few).renames, 5);
}

mod asking;
