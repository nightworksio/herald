//! What a view's requests are asked at, and what an answer that is no whole
//! listing leaves.

use super::*;

/// What GitHub's GraphQL listing of a repository reads from `answer`.
fn graphed(answer: Response) -> Result<Vec<u64>, Unpolled> {
    let (pulls, _) = listed(Forge::GitHub, true, (MOST_OPEN, MOST_PULLS), vec![answer]);
    pulls.map(|pulls| pulls.iter().map(|pull| pull.number).collect())
}

#[test]
fn a_graphql_answer_is_read_beside_its_errors_and_refused_by_what_they_say_without_data() {
    let mut partial = github_page(1..2, None);
    partial["errors"] = json!([{ "type": "FORBIDDEN", "message": "Resource not accessible" }]);
    assert_eq!(graphed(answer(200, &partial)), Ok(vec![1]));
    let declined = json!({ "errors": [{ "message": "Something went wrong" }] });
    assert_eq!(
        graphed(answer(200, &declined)),
        Err(Unpolled::Unreadable(
            "GitHub's open pull requests could not be read: the forge declined to do what was asked: Something went wrong".to_owned()
        ))
    );
    let limited =
        json!({ "errors": [{ "type": "RATE_LIMITED", "message": "API rate limit exceeded" }] });
    assert!(matches!(
        graphed(answer(200, &limited)),
        Err(Unpolled::RateLimited(_))
    ));
    let unseen = json!({ "data": { "repository": null },
        "errors": [{ "type": "NOT_FOUND", "path": ["repository"], "message": "Could not resolve" }] });
    assert_eq!(
        graphed(answer(200, &unseen)),
        Err(Unpolled::Unreadable(
            "GitHub's open pull requests could not be read: it names no repository the token may read".to_owned()
        ))
    );
}

#[test]
fn a_view_asks_github_s_graphql_at_the_endpoint_its_source_names_or_beside_its_api() {
    use herald_kinds::SourceConfig as _;
    for (owner, graphql, wanted) in [
        (
            true,
            Some("https://ghe.example/graph"),
            "https://ghe.example/graph",
        ),
        (true, None, "https://ghe.example/api/graphql"),
        (false, None, "https://ghe.example/api/graphql"),
    ] {
        let source = crate::ForgeSource {
            forge: Forge::GitHub,
            options: SourceOptions {
                repository: (!owner).then(|| "o/r".to_owned()),
                owner: owner.then(|| "o".to_owned()),
                api: Some("https://ghe.example/api/v3".to_owned()),
                graphql: graphql.map(ToOwned::to_owned),
                ..SourceOptions::default()
            },
            names: None,
            fitted: None,
        };
        let token = herald_kinds::Credential::Named(Secret::named("TOKEN", "t"));
        let queue = source.queue(Some(token)).unwrap();
        let http = ScriptedHttp::new(vec![answer(
            200,
            &json!({ "data": { "repository": { "visibility": "PUBLIC" } } }),
        )]);
        let (pull, _) = row(Forge::GitHub, &json!({}), None);
        let read = pollster::block_on(queue.completed(&http, Asked::default(), vec![pull]));
        assert!(read.is_ok(), "{read:?}");
        assert_eq!(http.asked()[0].0, wanted, "{owner}");
        assert!(http.requests()[0].headers.get("Authorization").is_some());
    }
}

#[test]
fn a_page_of_a_listing_the_forge_has_not_is_refused_and_its_link_is_never_followed() {
    let (missing, _) = listed(Forge::GitLab, false, LISTED, vec![answer(404, &json!({}))]);
    assert!(matches!(
        missing,
        Err(Unpolled::Answered { status: 404, .. })
    ));
    let linked = Response {
        headers: Headers::received([("Link", "<https://elsewhere.example/x>; rel=\"next\"")]),
        ..answer(200, &rest_page(1..3, Forge::GitLab))
    };
    let (pulls, asked) = listed(Forge::GitLab, false, LISTED, vec![linked]);
    assert_eq!(numbers(pulls), [1, 2]);
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_repository_whose_path_names_nothing_is_never_asked() {
    let origin = Origin::new(Forge::GitLab, &SourceOptions::default(), "o/..");
    let opened = Opened {
        origin: &origin,
        token: None,
        project: "r",
        graphql: "",
        visibility: None,
        most_open: 1,
        most_pulls: 1,
        stated: false,
        files: false,
        queue: false,
    };
    let http = ScriptedHttp::new(Vec::new());
    let refused = pollster::block_on(opened.files_of(&http as &dyn DynHttp, 1));
    assert!(
        matches!(&refused, Err(Unpolled::Unreadable(why)) if why.contains("is empty or a dot segment")),
        "{refused:?}"
    );
    assert_eq!(http.asked(), []);
}

#[test]
fn a_repository_its_listing_names_twice_is_seen_as_the_strictest_it_states() {
    for (first, second) in [("public", "private"), ("private", "public")] {
        let mut page = rest_page(1..3, Forge::GitHub);
        page[0]["base"] = json!({ "ref": "main", "repo": { "id": 1, "visibility": first } });
        page[1]["base"] = json!({ "ref": "main", "repo": { "id": 1, "visibility": second } });
        let origin = origin(Forge::GitHub);
        let opened = Opened {
            origin: &origin,
            token: None,
            project: "r",
            graphql: "",
            visibility: None,
            most_open: MOST_OPEN,
            most_pulls: 0,
            stated: true,
            files: false,
            queue: false,
        };
        let http = ScriptedHttp::new(vec![answer(200, &page)]);
        let pulls = pollster::block_on(opened.pulls(&http as &dyn DynHttp)).unwrap();
        let seen: Vec<Visibility> = pulls.iter().map(|pull| pull.visibility).collect();
        assert_eq!(seen, [Visibility::Private; 2]);
    }
}
