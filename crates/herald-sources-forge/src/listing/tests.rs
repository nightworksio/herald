use std::collections::BTreeMap;

use herald_testing::ScriptedHttp;
use lunarlight_http::Headers;
use lunarlight_secret::SecretText;
use serde_json::json;

use super::*;
use crate::SourceOptions;

const WHAT: &str = "the listing";

fn asking(http: &ScriptedHttp, cursor: Option<&Cursor>) -> Asked {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        ..SourceOptions::default()
    };
    let origin = Origin::new(Forge::GitHub, &options, "o/r");
    let http = http as &dyn DynHttp;
    pollster::block_on(Asked::asked(
        &http,
        (&origin, None),
        ("/things?state=all", WHAT),
        (cursor, "thing"),
        Ordered::ByChange,
    ))
    .unwrap()
}

fn answer(status: u16, body: &serde_json::Value) -> Response {
    Response {
        most: usize::MAX,
        status,
        headers: Headers::received(vec![("ETag".to_owned(), "\"new\"".to_owned())]),
        body: Some(body.to_string().into_bytes()),
    }
}

#[test]
fn a_listing_is_asked_under_both_kept_validators_and_kept_where_unchanged() {
    let kept = Validators {
        etag: Some("\"old\"".to_owned()),
        last_modified: Some("Wed, 18 Nov 2026 08:00:00 GMT".to_owned()),
    };
    let cursor = Cursor {
        listings: BTreeMap::from([("thing".to_owned(), kept.clone())]),
        ..Cursor::default()
    };
    let http = ScriptedHttp::new(vec![answer(304, &serde_json::Value::Null)]);
    let asked = asking(&http, Some(&cursor));
    let request = &http.requests()[0];
    let header = |name: &str| {
        request
            .headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.expose().to_string())
    };
    assert_eq!(header("If-None-Match").as_deref(), Some("\"old\""));
    assert_eq!(
        header("If-Modified-Since").as_deref(),
        Some("Wed, 18 Nov 2026 08:00:00 GMT")
    );
    assert!(!asked.changed());
    assert_eq!(asked.read(WHAT).unwrap(), (kept, None));
}

#[test]
fn a_changed_listing_is_read_with_its_new_validators_and_a_failure_is_refused() {
    let http = ScriptedHttp::new(vec![answer(200, &json!([]))]);
    let asked = asking(&http, None);
    assert!(asked.changed());
    let (kept, body) = asked.read(WHAT).unwrap();
    assert_eq!(kept.etag.as_deref(), Some("\"new\""));
    assert_eq!(body, Some(b"[]".as_slice()));
    let failed = ScriptedHttp::new(vec![answer(500, &json!([]))]);
    match asking(&failed, None).read(WHAT) {
        Err(Unpolled::Answered {
            status: 500,
            reason,
        }) => assert!(reason.contains(WHAT), "{reason}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rate_limited_listing_stops_as_one() {
    let limited = Response {
        most: usize::MAX,
        status: 403,
        headers: Headers::received([("X-RateLimit-Remaining", "0")]),
        body: Some(Vec::new()),
    };
    let http = ScriptedHttp::new(vec![limited]);
    match asking(&http, None).read(WHAT) {
        Err(Unpolled::RateLimited(reason)) => assert!(reason.contains(WHAT), "{reason}"),
        other => panic!("{other:?}"),
    }
}

const SINCE: &str = "2026-11-18T09:00:00Z";

const SECOND: &str = "https://api.github.com/repos/o/r/things?state=all&page=2";

fn marked() -> Cursor {
    Cursor {
        reached: BTreeMap::from([("thing".to_owned(), SINCE.parse().unwrap())]),
        ..Cursor::default()
    }
}

fn linked(updated: &str) -> Response {
    let mut response = answer(200, &json!([{ "updated_at": updated }]));
    response.headers.add(
        "Link".to_owned(),
        SecretText::plain(format!("<{SECOND}>; rel=\"next\"")),
    );
    response
}

#[test]
fn a_listing_is_read_back_by_its_link_and_each_page_s_body_is_read() {
    let http = ScriptedHttp::new(vec![
        linked("2026-11-18T10:00:00Z"),
        answer(200, &json!([{ "updated_at": SINCE }])),
    ]);
    let asked = asking(&http, Some(&marked()));
    assert_eq!(http.asked()[1].0, SECOND);
    let (kept, bodies) = asked.bodies(WHAT).unwrap();
    assert_eq!(kept.etag.as_deref(), Some("\"new\""));
    assert_eq!(bodies.len(), 2);
    assert_eq!(
        asked.read(WHAT).unwrap().1,
        Some(linked("2026-11-18T10:00:00Z").whole())
    );
    let found = asked.reaching(Found::default(), "thing");
    assert_eq!(found.reached["thing"].to_string(), "2026-11-18T10:00:00Z");
    assert!(!found.cut);
}

#[test]
fn a_listing_without_a_marker_reads_its_first_page_alone_and_an_unchanged_one_keeps_its_marker() {
    let http = ScriptedHttp::new(vec![linked("2026-11-18T10:00:00Z")]);
    let asked = asking(&http, None);
    assert_eq!(http.asked().len(), 1);
    assert_eq!(asked.bodies(WHAT).unwrap().1.len(), 1);
    let found = asked.reaching(Found::default(), "thing");
    assert_eq!(found.reached["thing"].to_string(), "2026-11-18T10:00:00Z");
    let quiet = ScriptedHttp::new(vec![answer(304, &serde_json::Value::Null)]);
    let unchanged = asking(&quiet, Some(&marked()));
    let found = unchanged.reaching(Found::default(), "thing");
    assert_eq!(found.reached["thing"].to_string(), SINCE);
    assert_eq!(unchanged.bodies(WHAT).unwrap().1, [] as [&[u8]; 0]);
}

#[test]
fn a_later_page_that_fails_refuses_the_listing() {
    let http = ScriptedHttp::new(vec![
        linked("2026-11-18T10:00:00Z"),
        answer(500, &json!([])),
    ]);
    match asking(&http, Some(&marked())).bodies(WHAT) {
        Err(Unpolled::Answered {
            status: 500,
            reason,
        }) => assert!(reason.contains(WHAT), "{reason}"),
        other => panic!("{other:?}"),
    }
}
