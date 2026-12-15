use herald_ports::{Erased, Response, Secret};
use herald_testing::ScriptedHttp;
use serde_json::{Value, json};

use super::*;

fn page(names: &[&str], next: Option<&str>) -> Response {
    Response {
        status: 200,
        headers: Vec::new(),
        body: json!({"data": {"repository": {"refs": {
            "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
            "nodes": names.iter().map(|name| json!({"name": name})).collect::<Vec<Value>>(),
        }}}})
        .to_string()
        .into_bytes(),
    }
}

fn names(
    http: &ScriptedHttp,
    (read, seen): (bool, &[&str]),
    pages: usize,
) -> Result<(Vec<String>, bool), Unpolled> {
    let token = Token::Named(Secret::new("GITHUB_TOKEN", "t"));
    let graphed = Graphed {
        endpoint: "https://api.github.com/graphql",
        token: Some(&token),
        path: "o/r",
        page: 2,
        pages,
        parse: 1 << 20,
    };
    let seen = |name: &str| seen.contains(&name);
    pollster::block_on(graphed.names(&Erased(http), (read, &seen)))
}

#[test]
fn a_repository_s_tags_are_listed_newest_commit_first_and_read_back_to_one_seen() {
    let http = ScriptedHttp::new(vec![
        page(&["v9", "v8"], Some("c1")),
        page(&["v7", "v6"], Some("c2")),
    ]);
    assert_eq!(
        names(&http, (true, &["v6"]), 4),
        Ok((
            ["v9", "v8", "v7", "v6"].map(ToOwned::to_owned).to_vec(),
            false
        ))
    );
    let bodies = http.bodies();
    assert_eq!(bodies[0]["variables"]["after"], Value::Null);
    assert_eq!(bodies[1]["variables"]["after"], "c1");
    assert_eq!(bodies[1]["variables"]["page"], 2);
    assert_eq!(bodies[0]["variables"]["owner"], "o");
    assert_eq!(bodies[0]["variables"]["name"], "r");
    assert!(
        bodies[0]["query"]
            .as_str()
            .unwrap()
            .contains("orderBy: {field: TAG_COMMIT_DATE, direction: DESC}")
    );
    let requests = http.requests();
    assert_eq!(requests[0].method, herald_ports::Method::Post);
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
    assert_eq!(
        names(&first, (false, &[]), 4),
        Ok((["v9", "v8"].map(ToOwned::to_owned).to_vec(), false))
    );
    let cut = ScriptedHttp::new(vec![
        page(&["v9", "v8"], Some("c1")),
        page(&["v7", "v6"], Some("c2")),
    ]);
    assert_eq!(
        names(&cut, (true, &[]), 2),
        Ok((
            ["v9", "v8", "v7", "v6"].map(ToOwned::to_owned).to_vec(),
            true
        ))
    );
    let ended = ScriptedHttp::new(vec![page(&["v1"], None)]);
    assert_eq!(
        names(&ended, (true, &[]), 2),
        Ok((vec!["v1".to_owned()], false))
    );
}

#[test]
fn an_answer_holding_no_listing_says_what_github_said() {
    let refused = ScriptedHttp::new(vec![Response {
        status: 200,
        headers: Vec::new(),
        body: br#"{"data": {"repository": null}, "errors": [{"message": "Could not resolve"}]}"#
            .to_vec(),
    }]);
    assert_eq!(
        names(&refused, (true, &[]), 2),
        Err(Unpolled::Unreadable(
            "GitHub's GraphQL listing of tags holds no tags: [{\"message\":\"Could not resolve\"}]"
                .to_owned()
        ))
    );
}

#[test]
fn a_source_lists_its_tags_through_graphql_on_github_with_a_token_alone() {
    let token = Token::Named(Secret::new("GITHUB_TOKEN", "t"));
    let options = SourceOptions::default();
    assert_eq!(
        tags_graph(Forge::GitHub, &options, Some(&token)).as_deref(),
        Some("https://api.github.com/graphql")
    );
    assert_eq!(tags_graph(Forge::GitHub, &options, None), None);
    assert_eq!(tags_graph(Forge::GitLab, &options, Some(&token)), None);
    assert_eq!(tags_graph(Forge::Forgejo, &options, Some(&token)), None);
}
