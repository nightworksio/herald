use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use herald_core::{Draft, Kind};
use herald_testing::ScriptedHttp;
use jiff::Timestamp;
use lunarlight_http::Headers;
use serde_json::{Value, json};

use super::*;
use crate::SourceOptions;

const API: &str = "https://api.github.com";

const FIRST: &str = "https://api.github.com/repos/o/r/items?per_page=2";

const STAMP: Stamp = Stamp::listed(UPDATED_AT);

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn origin(pages: usize) -> Origin {
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        page: NonZeroUsize::new(2),
        pages: NonZeroUsize::new(pages),
        ..SourceOptions::default()
    };
    Origin::new(Forge::GitHub, &options, "o/r")
}

fn listed(status: u16, times: &[&str], link: Option<&str>) -> Response {
    let items: Vec<Value> = times
        .iter()
        .map(|time| json!({ "updated_at": time }))
        .collect();
    Response {
        most: usize::MAX,
        status,
        headers: Headers::received(
            link.map(|link| vec![("Link".to_owned(), link.to_owned())])
                .unwrap_or_default(),
        ),
        body: Some(Value::Array(items).to_string().into_bytes()),
    }
}

fn next(url: &str) -> String {
    format!("<{url}>; rel=\"next\", <{API}/repos/o/r/items?page=9>; rel=\"last\"")
}

fn read(
    http: &ScriptedHttp,
    origin: &Origin,
    (first, since): (Response, Option<Timestamp>),
) -> Result<Back, Unpolled> {
    let erased = http as &dyn DynHttp;
    let further = Further::of(origin, None, "runs");
    let numbered = |number: usize| origin.get(&format!("/items?per_page=2&page={number}"), None);
    let held = |page: &Response| Held::dated((STAMP, origin.reading().parse), page.whole());
    pollster::block_on(back(
        &erased,
        further,
        ((first, FIRST.to_owned()), Before::Dated(since)),
        &numbered,
        &held,
    ))
}

fn asked(http: &ScriptedHttp) -> Vec<String> {
    http.asked().into_iter().map(|(url, _)| url).collect()
}

const SINCE: &str = "2026-01-01T00:00:00Z";

const READ: &str = "2025-12-31T23:59:59Z";

#[test]
fn the_next_page_is_the_one_a_link_header_names_as_next() {
    let linked = |link: &str| listed(200, &[], Some(link));
    assert_eq!(
        next_page(
            &linked(&next(&format!("{API}/repos/o/r/items?page=2"))),
            FIRST
        ),
        Some(NextPage::At(format!("{API}/repos/o/r/items?page=2")))
    );
    assert_eq!(
        next_page(
            &linked(
                "<https://a.example/x?page=1>; rel=\"first\",<https://a.example/x?page=3>;  rel=\"next\""
            ),
            "https://a.example/x?page=2"
        ),
        Some(NextPage::At("https://a.example/x?page=3".to_owned()))
    );
    assert_eq!(
        next_page(&linked("<https://a.example/x?page=1>; rel=\"prev\""), FIRST),
        None
    );
    assert_eq!(next_page(&linked("garbled"), FIRST), None);
    assert_eq!(next_page(&listed(200, &[], None), FIRST), None);
}

#[test]
fn a_poll_follows_a_link_under_the_api_until_a_page_holds_what_it_had_read() {
    let page = format!("{API}/repos/o/r/items?page=2");
    let http = ScriptedHttp::new(vec![listed(200, &["2026-01-02T00:00:00Z", READ], None)]);
    let first = listed(
        200,
        &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"],
        Some(next(&page).as_str()),
    );
    let back = read(&http, &origin(4), (first, Some(at(SINCE)))).unwrap();
    assert_eq!(back.pages().count(), 2);
    assert_eq!(back.newest, Some(at("2026-01-04T00:00:00Z")));
    assert!(!back.cut);
    assert_eq!(asked(&http), [page]);
    let requests = http.requests();
    let followed = &requests[0];
    assert!(
        followed
            .headers
            .iter()
            .any(|(name, _)| name == "X-GitHub-Api-Version")
    );
    assert_eq!(followed.most, origin(4).get("/items", None).unwrap().most);
}

#[test]
fn a_link_outside_the_api_is_not_followed_and_the_read_is_cut() {
    let http = ScriptedHttp::new(Vec::new());
    let first = listed(
        200,
        &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"],
        Some(next("https://elsewhere.example/repos/o/r/items?page=2").as_str()),
    );
    let back = read(&http, &origin(4), (first, Some(at(SINCE)))).unwrap();
    assert_eq!(back.pages().count(), 1);
    assert!(back.cut);
    assert_eq!(asked(&http), Vec::<String>::new());
    let prefixed = listed(
        200,
        &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"],
        Some(next(&format!("{API}.elsewhere.example/items?page=2")).as_str()),
    );
    let back = read(&http, &origin(4), (prefixed, Some(at(SINCE)))).unwrap();
    assert!(back.cut);
    assert_eq!(asked(&http), Vec::<String>::new());
}

#[test]
fn a_link_is_read_against_the_page_it_is_on_and_one_no_client_sends_is_not_followed() {
    let http = ScriptedHttp::new(vec![listed(200, &["2026-01-02T00:00:00Z", READ], None)]);
    let first = listed(
        200,
        &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"],
        Some("<items?per_page=2&page=2>; rel=\"next\""),
    );
    let back = read(&http, &origin(4), (first, Some(at(SINCE)))).unwrap();
    assert_eq!(back.pages().count(), 2);
    assert!(!back.cut);
    assert_eq!(
        asked(&http),
        [format!("{API}/repos/o/r/items?per_page=2&page=2")]
    );
    let http = ScriptedHttp::new(Vec::new());
    let unreadable = listed(
        200,
        &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"],
        Some(next(&format!("{API}/repos/o/r/items?page=2 3")).as_str()),
    );
    let back = read(&http, &origin(4), (unreadable, Some(at(SINCE)))).unwrap();
    assert_eq!(back.pages().count(), 1);
    assert!(back.cut);
    assert_eq!(asked(&http), Vec::<String>::new());
    let options = SourceOptions {
        repository: Some("o/r".to_owned()),
        api: Some("https://forge.example/api/v3".to_owned()),
        ..SourceOptions::default()
    };
    let enterprise = Origin::new(Forge::GitHub, &options, "o/r");
    let numbered = |number: usize| enterprise.get(&format!("/items?page={number}"), None);
    let beside = listed(200, &[], Some("</web/o/r/items?page=2>; rel=\"next\""));
    let page = (&beside, "https://forge.example/api/v3/repos/o/r/items");
    let next = Further::of(&enterprise, None, "runs")
        .next((page, &Held::named(Vec::<String>::new())), (2, &numbered));
    assert!(matches!(next, Ok(Next::Unasked)), "{next:?}");
}

#[test]
fn a_full_page_without_a_link_asks_for_the_next_by_its_number() {
    let http = ScriptedHttp::new(vec![listed(200, &["2025-12-31T00:00:00Z"], None)]);
    let first = listed(200, &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"], None);
    let back = read(&http, &origin(4), (first, Some(at(SINCE)))).unwrap();
    assert_eq!(back.pages().count(), 2);
    assert!(!back.cut);
    assert_eq!(
        asked(&http),
        [format!("{API}/repos/o/r/items?per_page=2&page=2")]
    );
}

#[test]
fn a_page_short_of_full_or_linking_to_no_next_page_ends_the_listing() {
    let http = ScriptedHttp::new(Vec::new());
    let short = listed(200, &["2026-01-04T00:00:00Z"], None);
    let back = read(&http, &origin(4), (short, Some(at(SINCE)))).unwrap();
    assert_eq!(back.pages().count(), 1);
    assert!(!back.cut);
    let last = listed(
        200,
        &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"],
        Some("<https://api.github.com/repos/o/r/items?page=1>; rel=\"first\""),
    );
    let back = read(&http, &origin(4), (last, Some(at(SINCE)))).unwrap();
    assert_eq!(back.pages().count(), 1);
    assert!(!back.cut);
    assert_eq!(asked(&http), Vec::<String>::new());
}

#[test]
fn a_poll_without_a_marker_reads_the_first_page_alone() {
    let http = ScriptedHttp::new(Vec::new());
    let first = listed(
        200,
        &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"],
        Some(next(&format!("{API}/repos/o/r/items?page=2")).as_str()),
    );
    let back = read(&http, &origin(4), (first, None)).unwrap();
    assert_eq!(back.pages().count(), 1);
    assert_eq!(back.newest, Some(at("2026-01-04T00:00:00Z")));
    assert!(!back.cut);
    assert_eq!(asked(&http), Vec::<String>::new());
}

#[test]
fn a_poll_reads_at_most_its_pages_and_says_it_was_cut() {
    let newer = |time: &str| listed(200, &[time, time], None);
    let http = ScriptedHttp::new(vec![
        newer("2026-01-04T00:00:00Z"),
        newer("2026-01-03T00:00:00Z"),
    ]);
    let back = read(
        &http,
        &origin(2),
        (newer("2026-01-05T00:00:00Z"), Some(at(SINCE))),
    )
    .unwrap();
    assert_eq!(back.pages().count(), 2);
    assert!(back.cut);
    assert_eq!(
        asked(&http),
        [format!("{API}/repos/o/r/items?per_page=2&page=2")]
    );
}

#[test]
fn a_later_page_that_fails_ends_the_read_and_one_rate_limited_or_unreached_fails_it() {
    let first = || listed(200, &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"], None);
    let http = ScriptedHttp::new(vec![listed(500, &[], None)]);
    let back = read(&http, &origin(4), (first(), Some(at(SINCE)))).unwrap();
    assert_eq!(back.pages().count(), 2);
    assert_eq!(back.later()[0].status, 500);
    assert!(!back.cut);
    let limited = ScriptedHttp::new(vec![listed(429, &[], None)]);
    assert!(matches!(
        read(&limited, &origin(4), (first(), Some(at(SINCE)))),
        Err(Unpolled::RateLimited(_))
    ));
    let unreached = ScriptedHttp::new(Vec::new());
    assert!(matches!(
        read(&unreached, &origin(4), (first(), Some(at(SINCE)))),
        Err(Unpolled::Unreachable(_))
    ));
}

fn event(identity: &str, title: &str) -> Event {
    Event::normalise(Draft {
        identity: identity.to_owned(),
        kind: Kind::ISSUE,
        project: "r".to_owned(),
        title: title.to_owned(),
        body: String::new(),
        links: BTreeMap::new(),
        attributes: BTreeMap::new(),
        occurred: Timestamp::UNIX_EPOCH,
    })
    .unwrap()
}

#[test]
fn an_item_listed_on_two_pages_is_kept_once_where_it_was_first_found() {
    let kept = once(vec![
        event("github.com/7/issue/1", "first"),
        event("github.com/7/issue/2", "other"),
        event("github.com/7/issue/1", "again"),
    ]);
    let read: Vec<(&str, &str)> = kept
        .iter()
        .map(|event| (event.identity().as_str(), event.title()))
        .collect();
    assert_eq!(
        read,
        [
            ("github.com/7/issue/1", "first"),
            ("github.com/7/issue/2", "other")
        ]
    );
}
