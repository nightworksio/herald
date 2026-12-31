use herald_testing::ScriptedHttp;
use lunarlight_http::{Headers, Method, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::*;

fn tag(name: &str) -> Value {
    json!({"name": name, "target": {
        "__typename": "Commit", "oid": "c0", "committedDate": "2026-11-01T00:00:00Z",
    }})
}

fn page_of(tags: &[Value], next: Option<&str>) -> Response {
    let body = json!({"data": {"repository": {"refs": {
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
        "nodes": tags,
    }}}});
    Response::new(200, Headers::new(), body.to_string().into_bytes())
}

fn page(names: &[&str], next: Option<&str>) -> Response {
    let tags: Vec<Value> = names.iter().map(|name| tag(name)).collect();
    page_of(&tags, next)
}

fn tags(
    http: &ScriptedHttp,
    seen: Option<&[&str]>,
    pages: usize,
) -> Result<(Vec<Listed>, bool), Unpolled> {
    let token = Token::Named(Secret::named("GITHUB_TOKEN", "t"));
    let graphed = Graphed {
        api: "https://api.github.com",
        endpoint: "https://api.github.com/graphql",
        token: Some(&token),
        path: "o/r",
        page: 2,
        pages,
        parse: 1 << 20,
    };
    let seen = seen.map(|seen| seen.iter().map(|name| (*name).to_owned()).collect());
    pollster::block_on(graphed.tags(http, seen))
}

fn names(
    http: &ScriptedHttp,
    seen: Option<&[&str]>,
    pages: usize,
) -> Result<(Vec<String>, bool), Unpolled> {
    tags(http, seen, pages).map(|(listed, cut)| {
        let names = listed.iter().map(|tag| tag.name().to_owned()).collect();
        (names, cut)
    })
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_repository_s_tags_are_listed_newest_commit_first_and_read_back_to_one_seen() {
    let http = ScriptedHttp::new(vec![
        page(&["v9", "v8"], Some("c1")),
        page(&["v8", "v6"], Some("c2")),
    ]);
    assert_eq!(
        names(&http, Some(&["v6"]), 4),
        Ok((owned(&["v9", "v8", "v6"]), false))
    );
    let bodies = http.bodies();
    assert_eq!(bodies[0]["variables"]["after"], Value::Null);
    assert_eq!(bodies[1]["variables"]["after"], "c1");
    assert_eq!(bodies[1]["variables"]["first"], 2);
    assert_eq!(bodies[0]["variables"]["owner"], "o");
    assert_eq!(bodies[0]["variables"]["name"], "r");
    assert!(
        bodies[0]["query"]
            .as_str()
            .unwrap()
            .contains("orderBy: {field: TAG_COMMIT_DATE, direction: DESC}")
    );
    let requests = http.requests();
    assert_eq!(requests[0].method, Method::Post);
    assert!(
        requests[0]
            .headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("authorization"))
    );
}

#[test]
fn a_first_read_lists_one_page_and_one_that_reaches_its_most_pages_is_cut() {
    let first = ScriptedHttp::new(vec![page(&["v9", "v8"], Some("c1"))]);
    assert_eq!(names(&first, None, 4), Ok((owned(&["v9", "v8"]), false)));
    let cut = ScriptedHttp::new(vec![
        page(&["v9", "v8"], Some("c1")),
        page(&["v7", "v6"], Some("c2")),
    ]);
    assert_eq!(
        names(&cut, Some(&["v1"]), 2),
        Ok((owned(&["v9", "v8", "v7", "v6"]), true))
    );
    let ended = ScriptedHttp::new(vec![page(&["v1"], None)]);
    assert_eq!(names(&ended, Some(&["v0"]), 2), Ok((owned(&["v1"]), false)));
}

#[test]
fn a_listing_that_held_no_tag_when_it_was_read_before_is_read_back_too() {
    let http = ScriptedHttp::new(vec![page(&["v3", "v2"], Some("c1")), page(&["v1"], None)]);
    assert_eq!(
        names(&http, Some(&[]), 4),
        Ok((owned(&["v3", "v2", "v1"]), false))
    );
}

#[test]
fn a_tag_is_listed_in_full_and_one_the_listing_gives_no_time_of_by_its_name() {
    let annotated = json!({"name": "v2", "target": {
        "__typename": "Tag", "oid": "t0", "message": "Second",
        "tagger": {"date": "2026-11-02T00:00:00Z"},
        "target": {"__typename": "Commit", "oid": "c0", "committedDate": "2026-11-01T00:00:00Z"},
    }});
    let nested = json!({"name": "v1", "target": {
        "__typename": "Tag", "oid": "t1", "message": "First", "tagger": null,
        "target": {"__typename": "Tag", "oid": "t2"},
    }});
    let http = ScriptedHttp::new(vec![page_of(&[annotated, nested], None)]);
    assert_eq!(
        tags(&http, None, 1),
        Ok((
            vec![
                Listed::Read(crate::wire::ForgeTag {
                    name: "v2".to_owned(),
                    message: Some("Second".to_owned()),
                    date: Some("2026-11-02T00:00:00Z".parse().unwrap()),
                }),
                Listed::Named("v1".to_owned()),
            ],
            false
        ))
    );
}

#[test]
fn a_repository_github_shows_none_of_is_not_found_and_a_refusal_says_what_github_said() {
    let answered = |body: &str| {
        let http = ScriptedHttp::new(vec![Response::new(
            200,
            Headers::new(),
            body.as_bytes().to_vec(),
        )]);
        names(&http, None, 2)
    };
    assert!(matches!(
        answered(
            r#"{"data": {"repository": null}, "errors": [{"type": "NOT_FOUND", "path": ["repository"], "message": "Could not resolve"}]}"#
        ),
        Err(Unpolled::Answered { status: 404, .. })
    ));
    assert_eq!(
        answered(r#"{"data": null, "errors": [{"message": "too complex"}]}"#),
        Err(Unpolled::Unreadable(
            "GitHub's GraphQL listing of tags could not be read: the forge declined to do what was asked: too complex"
                .to_owned()
        ))
    );
}

#[test]
fn a_source_lists_its_tags_through_graphql_on_github_with_a_token_alone() {
    let token = Token::Named(Secret::named("GITHUB_TOKEN", "t"));
    let options = SourceOptions::default();
    assert_eq!(
        tags_graph(Forge::GitHub, &options, Some(&token)).as_deref(),
        Some("https://api.github.com/graphql")
    );
    assert_eq!(tags_graph(Forge::GitHub, &options, None), None);
    assert_eq!(tags_graph(Forge::GitLab, &options, Some(&token)), None);
    assert_eq!(tags_graph(Forge::Forgejo, &options, Some(&token)), None);
}
