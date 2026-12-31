use lunarlight_http::Method;
use lunarlight_secret::Secret;

use super::*;

const TAGS: &str = "https://forge.example/api/repos/o/r/tags?per_page=30";

fn listed(names: &[&str]) -> Value {
    Value::Array(
        names
            .iter()
            .map(|name| json!({"name": name, "commit": {"sha": format!("c-{name}")}}))
            .collect(),
    )
}

fn pointed() -> Response {
    answer(
        200,
        &json!({"object": {"type": "tag", "sha": OBJECT}}),
        None,
    )
}

fn annotated(name: &str) -> Response {
    answer(
        200,
        &json!({"tag": name, "message": "Notes", "tagger": {"date": "2026-11-02T10:00:00Z"}, "object": {"type": "commit", "sha": COMMIT}}),
        None,
    )
}

fn kept_tags(seen_names: &[&str]) -> Cursor {
    let identities: Vec<String> = seen_names
        .iter()
        .map(|name| format!("forge.example/7/{name}"))
        .collect();
    let identities: Vec<&str> = identities.iter().map(String::as_str).collect();
    Cursor {
        signals: BTreeMap::from([(
            Signal::Tag,
            Validators {
                etag: Some("t1".to_owned()),
                last_modified: None,
            },
        )]),
        ..seen(&identities)
    }
}

#[test]
fn github_s_tags_by_name_are_read_whole_with_no_validators_so_a_new_one_listed_past_seen_ones_is_found()
 {
    let second = format!("{TAGS}&page=2");
    let http = ScriptedHttp::new(vec![
        Response {
            headers: Headers::received(vec![(
                "Link".to_owned(),
                format!("<{second}>; rel=\"next\""),
            )]),
            ..answer(200, &listed(&["v2", "v1"]), Some("t2"))
        },
        repository(Forge::GitHub),
        answer(200, &listed(&["v10"]), None),
        pointed(),
        annotated("v10"),
    ]);
    let source = releases(Forge::GitHub, &[Signal::Tag], (PrereleaseRule::Either, 0));
    let found = polled(&source, &http, Some(&kept_tags(&["v2", "v1"])))
        .unwrap()
        .unwrap();
    assert_eq!(
        identities(&found),
        [("forge.example/7/v10", Some(Signal::Tag))]
    );
    let asked = http.asked();
    assert_eq!(asked[0], (TAGS.to_owned(), None));
    assert_eq!(asked[2].0, second);
    assert_eq!(
        found.signals.get(&Signal::Tag),
        Some(&Validators::default())
    );
    assert!(!found.cut);
}

#[test]
fn github_s_tags_are_listed_through_graphql_where_the_source_has_a_token() {
    let graph = "https://forge.example/api/graphql";
    let source = Releases {
        token: Some(Token::Named(Secret::named("GITHUB_TOKEN", "t"))),
        graphql: Some(graph.to_owned()),
        ..releases(Forge::GitHub, &[Signal::Tag], (PrereleaseRule::Either, 0))
    };
    let page = json!({"data": {"repository": {"refs": {
        "pageInfo": {"hasNextPage": true, "endCursor": "c1"},
        "nodes": [
            {"name": "v3", "target": {"__typename": "Commit", "oid": "c3", "committedDate": "2026-11-03T00:00:00Z"}},
            {"name": "v2", "target": {"__typename": "Commit", "oid": "c2", "committedDate": "2026-11-02T00:00:00Z"}},
        ],
    }}}});
    let http = ScriptedHttp::new(vec![repository(Forge::GitHub), answer(200, &page, None)]);
    let found = polled(&source, &http, Some(&kept_tags(&["v2"])))
        .unwrap()
        .unwrap();
    assert_eq!(
        identities(&found),
        [("forge.example/7/v3", Some(Signal::Tag))]
    );
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(
        asked,
        [
            "https://forge.example/api/repos/o/r".to_owned(),
            graph.to_owned()
        ]
    );
    assert_eq!(http.requests()[1].method, Method::Post);
    assert_eq!(
        found.signals.get(&Signal::Tag),
        Some(&Validators::default())
    );
    let untokened = releases(Forge::GitHub, &[Signal::Tag], (PrereleaseRule::Either, 0));
    let rest = ScriptedHttp::new(vec![
        answer(200, &listed(&["v2"]), None),
        repository(Forge::GitHub),
    ]);
    let found = polled(&untokened, &rest, Some(&kept_tags(&["v2"])))
        .unwrap()
        .unwrap();
    assert_eq!(identities(&found), []);
    assert_eq!(rest.asked()[0], (TAGS.to_owned(), None));
}
