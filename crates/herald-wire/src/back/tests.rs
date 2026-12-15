use herald_ports::{Answered as _, Unread};
use herald_testing::ScriptedHttp;
use lunarlight_http::{Headers, Method};
use lunarlight_secret::SecretText;
use serde_json::json;

use super::*;

const STAMP: Stamp = Stamp::listed("updated_at");

const PARSE: usize = 1 << 20;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn page(status: u16, times: &[&str]) -> Response {
    let items: Vec<Value> = times
        .iter()
        .map(|time| json!({ "updated_at": time }))
        .collect();
    Response::new(
        status,
        Headers::new(),
        Value::Array(items).to_string().into_bytes(),
    )
}

fn numbered(number: usize) -> Request {
    Request::new(
        Method::Get,
        SecretText::plain(format!("https://api.example/items?page={number}")),
    )
}

const FIRST: &str = "https://api.example/items?page=1";

type Naming = dyn Fn(Page<'_>, &Held, usize) -> Result<Next, String> + Sync;

const BY_NUMBER: &Naming = &|_, _, number| Ok(Next::Asked(numbered(number)));

fn read_through(
    http: &ScriptedHttp,
    (first, pages): (Response, usize),
    since: Option<Timestamp>,
    next: &Naming,
) -> Result<Back, String> {
    let reach = Reach {
        before: Before::Dated(since),
        pages,
    };
    read_reaching(http, (first, reach), next)
}

fn read_reaching(
    http: &ScriptedHttp,
    (first, reach): (Response, Reach<'_>),
    next: &Naming,
) -> Result<Back, String> {
    let erased = http as &dyn DynHttp;
    let held = |page: &Response| Held::dated((STAMP, PARSE), page.whole());
    let answered = |sent: Result<Response, Unread>| sent.map_err(|error| error.to_string());
    pollster::block_on(read(
        &erased,
        ((first, FIRST.to_owned()), reach),
        next,
        &held,
        &answered,
    ))
}

const BACK: usize = 4;

#[test]
fn a_page_dates_its_items_and_holds_one_read_where_an_item_is_older_than_the_marker() {
    let first = || page(200, &["2026-01-03T00:00:00Z", "2026-01-01T00:00:00Z"]);
    let held = Held::dated((STAMP, PARSE), first().whole()).unwrap();
    assert_eq!(held.items(), 2);
    assert_eq!(held.newest(), Some(at("2026-01-03T00:00:00Z")));
    let read_on = |since: Option<&str>| {
        let http = ScriptedHttp::new(vec![page(200, &[])]);
        let read = read_through(&http, (first(), 2), since.map(at), BY_NUMBER).unwrap();
        read.pages().count() == 2
    };
    assert!(!read_on(Some("2026-01-02T00:00:00Z")));
    for since in ["2026-01-01T00:00:00Z", "2025-12-31T00:00:00Z"] {
        assert!(read_on(Some(since)), "{since}");
    }
    assert!(!read_on(None));
}

#[test]
fn a_page_wrapping_its_items_is_dated_under_its_keys_and_an_item_without_a_time_is_counted() {
    let body = json!({ "data": { "runs": [
        { "created": "2026-01-02T00:00:00Z" },
        { "created": "not a time" },
        {}
    ] } })
    .to_string()
    .into_bytes();
    let held = Held::dated((Stamp::under(&["data", "runs"], "created"), PARSE), &body).unwrap();
    assert_eq!(held.items(), 3);
    assert_eq!(held.newest(), Some(at("2026-01-02T00:00:00Z")));
    assert_eq!(
        Held::dated((Stamp::under(&["data", "jobs"], "created"), PARSE), &body),
        None
    );
}

#[test]
fn a_page_that_is_no_listing_or_runs_past_what_is_parsed_is_not_weighed() {
    let listed = page(200, &["2026-01-01T00:00:00Z"])
        .body
        .unwrap_or_default();
    assert_eq!(Held::dated((STAMP, listed.len() - 1), &listed), None);
    assert!(Held::dated((STAMP, listed.len()), &listed).is_some());
    assert_eq!(Held::dated((STAMP, PARSE), b"not json"), None);
    assert_eq!(Held::dated((STAMP, PARSE), br#"{"a":1}"#), None);
}

#[test]
fn a_listing_changed_unless_its_first_page_answers_that_nothing_did() {
    assert!(Back::alone(page(200, &[])).changed());
    let unchanged = Back::alone(page(status::NOT_MODIFIED, &[]));
    assert!(!unchanged.changed());
    assert_eq!(unchanged.pages().count(), 1);
    assert_eq!(unchanged.newest, None);
    assert!(!unchanged.cut);
}

#[test]
fn a_first_poll_reads_the_first_page_alone_and_dates_it() {
    let http = ScriptedHttp::new(Vec::new());
    let first = (page(200, &["2026-01-03T00:00:00Z"]), 4);
    let read = read_through(&http, first, None, BY_NUMBER).unwrap();
    assert_eq!(read.pages().count(), 1);
    assert_eq!(read.newest, Some(at("2026-01-03T00:00:00Z")));
    assert!(!read.cut);
    assert_eq!(http.asked(), Vec::new());
}

#[test]
fn a_poll_reads_back_until_a_page_holds_what_the_poll_before_had_read() {
    let http = ScriptedHttp::new(vec![
        page(200, &["2026-01-04T00:00:00Z", "2026-01-03T00:00:00Z"]),
        page(200, &["2026-01-02T00:00:00Z", "2026-01-01T00:00:00Z"]),
        page(200, &["2025-12-31T00:00:00Z"]),
    ]);
    let first = page(200, &["2026-01-06T00:00:00Z", "2026-01-05T00:00:00Z"]);
    let read = read_through(
        &http,
        (first, BACK),
        Some(at("2026-01-01T00:00:00Z")),
        BY_NUMBER,
    )
    .unwrap();
    assert_eq!(read.pages().count(), 4);
    assert_eq!(read.newest, Some(at("2026-01-06T00:00:00Z")));
    assert!(!read.cut);
    assert_eq!(
        http.asked(),
        [
            ("https://api.example/items?page=2".to_owned(), None),
            ("https://api.example/items?page=3".to_owned(), None),
            ("https://api.example/items?page=4".to_owned(), None),
        ]
    );
}

#[test]
fn a_poll_reading_back_stops_at_its_most_pages_and_is_cut() {
    let http = ScriptedHttp::new(vec![page(200, &["2026-01-04T00:00:00Z"])]);
    let first = page(200, &["2026-01-05T00:00:00Z"]);
    let read = read_through(
        &http,
        (first, 2),
        Some(at("2026-01-01T00:00:00Z")),
        BY_NUMBER,
    )
    .unwrap();
    assert_eq!(read.pages().count(), 2);
    assert!(read.cut);
    assert_eq!(http.asked().len(), 1);
}

#[test]
fn a_next_page_herald_does_not_ask_for_cuts_the_read_and_a_listing_that_ends_does_not() {
    let since = Some(at("2026-01-01T00:00:00Z"));
    let first = || page(200, &["2026-01-05T00:00:00Z"]);
    let http = ScriptedHttp::new(Vec::new());
    let unasked = |_: Page<'_>, _: &Held, _: usize| -> Result<Next, String> { Ok(Next::Unasked) };
    let read = read_through(&http, (first(), BACK), since, &unasked).unwrap();
    assert_eq!(read.pages().count(), 1);
    assert!(read.cut);
    let ended = |_: Page<'_>, _: &Held, _: usize| -> Result<Next, String> { Ok(Next::Ended) };
    let read = read_through(&http, (first(), BACK), since, &ended).unwrap();
    assert_eq!(read.pages().count(), 1);
    assert!(!read.cut);
    assert_eq!(http.asked(), Vec::new());
}

#[test]
fn a_later_page_that_is_no_success_or_no_listing_ends_the_read_as_it_was_answered() {
    let since = Some(at("2026-01-01T00:00:00Z"));
    let http = ScriptedHttp::new(vec![page(502, &[]), page(200, &[])]);
    let read = read_through(
        &http,
        (page(200, &["2026-01-05T00:00:00Z"]), BACK),
        since,
        BY_NUMBER,
    )
    .unwrap();
    assert_eq!(read.pages().count(), 2);
    assert_eq!(read.later()[0].status, 502);
    assert!(!read.cut);
    assert_eq!(http.asked().len(), 1);
    let unread = Response::new(200, Headers::new(), b"not json".to_vec());
    let http = ScriptedHttp::new(vec![unread]);
    let read = read_through(
        &http,
        (page(200, &["2026-01-05T00:00:00Z"]), BACK),
        since,
        BY_NUMBER,
    )
    .unwrap();
    assert_eq!(read.pages().count(), 2);
    assert_eq!(read.newest, Some(at("2026-01-05T00:00:00Z")));
    assert_eq!(http.asked().len(), 1);
}

#[test]
fn a_first_page_that_is_no_success_is_read_alone() {
    let http = ScriptedHttp::new(Vec::new());
    let read = read_through(
        &http,
        (page(status::NOT_MODIFIED, &[]), BACK),
        Some(at("2026-01-01T00:00:00Z")),
        BY_NUMBER,
    )
    .unwrap();
    assert_eq!(read.pages().count(), 1);
    assert!(!read.changed());
    assert_eq!(http.asked(), Vec::new());
}

#[test]
fn a_next_page_that_cannot_be_named_or_whose_answer_is_refused_fails_the_read() {
    let since = Some(at("2026-01-01T00:00:00Z"));
    let first = || page(200, &["2026-01-05T00:00:00Z"]);
    let http = ScriptedHttp::new(Vec::new());
    let unnamed =
        |_: Page<'_>, _: &Held, _: usize| -> Result<Next, String> { Err("unnamed".to_owned()) };
    assert_eq!(
        read_through(&http, (first(), BACK), since, &unnamed).unwrap_err(),
        "unnamed"
    );
    assert_eq!(http.asked(), Vec::new());
    assert_eq!(
        read_through(&http, (first(), BACK), since, BY_NUMBER).unwrap_err(),
        "https://api.example/items?[REDACTED] did not answer in time: no answer is scripted"
    );
    assert_eq!(http.asked().len(), 1);
}

#[test]
fn each_next_page_is_named_from_the_url_its_page_was_asked_at() {
    let since = Some(at("2026-01-01T00:00:00Z"));
    let http = ScriptedHttp::new(vec![page(200, &["2026-01-04T00:00:00Z"])]);
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let noted = std::sync::Arc::clone(&seen);
    let naming = move |(_, url): Page<'_>, _: &Held, number: usize| -> Result<Next, String> {
        noted.lock().unwrap().push(url.to_owned());
        Ok(Next::Asked(numbered(number)))
    };
    let first = page(200, &["2026-01-05T00:00:00Z"]);
    let read = read_through(&http, (first, 2), since, &naming).unwrap();
    assert_eq!(read.later().len(), 1);
    assert!(read.cut);
    assert_eq!(
        *seen.lock().unwrap(),
        [
            FIRST.to_owned(),
            "https://api.example/items?page=2".to_owned()
        ]
    );
}

#[test]
fn an_item_whose_field_holds_no_time_is_dated_by_the_field_it_falls_back_on() {
    let body = json!([
        { "published_at": "2026-01-04T00:00:00Z", "created_at": "2026-01-01T00:00:00Z" },
        { "published_at": null, "created_at": "2026-01-05T00:00:00Z" },
        { "created_at": "not a time" }
    ])
    .to_string()
    .into_bytes();
    let published = Stamp::listed("published_at");
    let held = Held::dated((published.or("created_at"), PARSE), &body).unwrap();
    assert_eq!(held.items(), 3);
    assert_eq!(held.newest(), Some(at("2026-01-05T00:00:00Z")));
    let alone = Held::dated((published, PARSE), &body).unwrap();
    assert_eq!(alone.newest(), Some(at("2026-01-04T00:00:00Z")));
}

#[test]
fn a_listing_held_to_what_changed_since_the_mark_is_read_whole_and_a_first_poll_reads_one_page() {
    let since = Some(at("2026-01-02T00:00:00Z"));
    let whole = |pages| Reach {
        before: Before::Whole(since),
        pages,
    };
    let http = ScriptedHttp::new(vec![
        page(200, &["2026-01-01T00:00:00Z"]),
        page(200, &["2026-01-03T00:00:00Z"]),
    ]);
    let ending = |_: Page<'_>, _: &Held, number: usize| -> Result<Next, String> {
        Ok(if number <= 3 {
            Next::Asked(numbered(number))
        } else {
            Next::Ended
        })
    };
    let first = page(200, &["2026-01-04T00:00:00Z"]);
    let read = read_reaching(&http, (first, whole(4)), &ending).unwrap();
    assert_eq!(read.pages().count(), 3);
    assert_eq!(read.newest, Some(at("2026-01-04T00:00:00Z")));
    assert!(!read.cut);
    let http = ScriptedHttp::new(vec![page(200, &["2026-01-03T00:00:00Z"])]);
    let first = page(200, &["2026-01-01T00:00:00Z"]);
    let read = read_reaching(&http, (first, whole(2)), BY_NUMBER).unwrap();
    assert_eq!(read.pages().count(), 2);
    assert!(read.cut);
    let http = ScriptedHttp::new(Vec::new());
    let first_poll = Reach {
        before: Before::Whole(None),
        pages: 4,
    };
    let first = page(200, &["2026-01-04T00:00:00Z"]);
    let read = read_reaching(&http, (first, first_poll), BY_NUMBER).unwrap();
    assert_eq!(read.pages().count(), 1);
    assert_eq!(read.newest, Some(at("2026-01-04T00:00:00Z")));
    assert!(!read.cut);
}

#[test]
fn a_listing_in_no_order_is_read_whole_a_first_poll_s_too_and_cut_at_its_most_pages() {
    let every = |pages| Reach {
        before: Before::Every,
        pages,
    };
    let ending = |_: Page<'_>, _: &Held, number: usize| -> Result<Next, String> {
        Ok(if number <= 3 {
            Next::Asked(numbered(number))
        } else {
            Next::Ended
        })
    };
    let http = ScriptedHttp::new(vec![
        page(200, &["2026-01-01T00:00:00Z"]),
        page(200, &["2026-01-01T00:00:00Z"]),
    ]);
    let first = page(200, &["2026-01-01T00:00:00Z"]);
    let read = read_reaching(&http, (first, every(4)), &ending).unwrap();
    assert_eq!(read.pages().count(), 3);
    assert!(!read.cut);
    let http = ScriptedHttp::new(vec![page(200, &["2026-01-01T00:00:00Z"])]);
    let first = page(200, &["2026-01-01T00:00:00Z"]);
    let read = read_reaching(&http, (first, every(2)), BY_NUMBER).unwrap();
    assert_eq!(read.pages().count(), 2);
    assert!(read.cut);
}

#[test]
fn a_listing_by_name_is_read_back_where_it_was_read_before_to_a_page_holding_a_name_seen() {
    let names = |names: &[&str]| Response {
        most: usize::MAX,
        status: 200,
        headers: Headers::new(),
        body: Some(
            json!(
                names
                    .iter()
                    .map(|name| json!({ "name": name }))
                    .collect::<Vec<_>>()
            )
            .to_string()
            .into_bytes(),
        ),
    };
    let seen = |name: &str| name == "v1";
    let held = |page: &Response| {
        let listed: Vec<Value> = serde_json::from_slice(page.whole()).ok()?;
        Some(Held::named(listed.iter().filter_map(|item| {
            item.get("name")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        })))
    };
    let read = |http: &ScriptedHttp, (read, pages): (bool, usize)| {
        let reach = Reach {
            before: Before::Named { read, seen: &seen },
            pages,
        };
        let answered = |sent: Result<Response, Unread>| sent.map_err(|error| error.to_string());
        pollster::block_on(super::read(
            http as &dyn DynHttp,
            ((names(&["v4", "v3"]), FIRST.to_owned()), reach),
            BY_NUMBER,
            &held,
            &answered,
        ))
        .unwrap()
    };
    let http = ScriptedHttp::new(vec![names(&["v2", "v1"]), names(&["v0"])]);
    let back = read(&http, (true, 4));
    assert_eq!(back.pages().count(), 2);
    assert_eq!(back.newest, None);
    assert!(!back.cut);
    let http = ScriptedHttp::new(vec![names(&["v2"])]);
    let back = read(&http, (true, 2));
    assert_eq!(back.pages().count(), 2);
    assert!(back.cut);
    let http = ScriptedHttp::new(Vec::new());
    let back = read(&http, (false, 4));
    assert_eq!(back.pages().count(), 1);
    assert!(!back.cut);
    assert_eq!(
        format!("{:?}", held(&names(&["v4", "v3"])).unwrap()),
        "Held { items: 2 }"
    );
}
