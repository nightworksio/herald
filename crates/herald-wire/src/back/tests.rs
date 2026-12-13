use herald_ports::{Method, SecretText};
use herald_testing::ScriptedHttp;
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
    Response {
        status,
        headers: Vec::new(),
        body: Value::Array(items).to_string().into_bytes(),
    }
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
    (first, reach): (Response, Reach),
    since: Option<Timestamp>,
    next: &Naming,
) -> Result<Back, String> {
    let erased = Erased(http as &dyn DynHttp);
    let held = move |page: &Response| Held::dated((STAMP, PARSE), &page.body, since);
    let answered = |sent: Result<Response, HttpError>| sent.map_err(|error| error.to_string());
    pollster::block_on(read(
        &erased,
        ((first, FIRST.to_owned()), reach),
        next,
        &held,
        &answered,
    ))
}

const BACK: Reach = Reach {
    back: true,
    pages: 4,
};

#[test]
fn a_page_dates_its_items_and_holds_one_read_where_an_item_is_older_than_the_marker() {
    let body = page(200, &["2026-01-03T00:00:00Z", "2026-01-01T00:00:00Z"]).body;
    assert_eq!(
        Held::dated((STAMP, PARSE), &body, Some(at("2026-01-02T00:00:00Z"))),
        Some(Held {
            items: 2,
            reached: true,
            newest: Some(at("2026-01-03T00:00:00Z")),
        })
    );
    for since in ["2026-01-01T00:00:00Z", "2025-12-31T00:00:00Z"] {
        assert_eq!(
            Held::dated((STAMP, PARSE), &body, Some(at(since))).map(|held| held.reached),
            Some(false)
        );
    }
    assert_eq!(
        Held::dated((STAMP, PARSE), &body, None).map(|held| held.reached),
        Some(false)
    );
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
    assert_eq!(
        Held::dated(
            (Stamp::under(&["data", "runs"], "created"), PARSE),
            &body,
            Some(at("2026-01-01T00:00:00Z"))
        ),
        Some(Held {
            items: 3,
            reached: false,
            newest: Some(at("2026-01-02T00:00:00Z")),
        })
    );
    assert_eq!(
        Held::dated(
            (Stamp::under(&["data", "jobs"], "created"), PARSE),
            &body,
            None
        ),
        None
    );
}

#[test]
fn a_page_that_is_no_listing_or_runs_past_what_is_parsed_is_not_weighed() {
    let listed = page(200, &["2026-01-01T00:00:00Z"]).body;
    assert_eq!(Held::dated((STAMP, listed.len() - 1), &listed, None), None);
    assert!(Held::dated((STAMP, listed.len()), &listed, None).is_some());
    assert_eq!(Held::dated((STAMP, PARSE), b"not json", None), None);
    assert_eq!(Held::dated((STAMP, PARSE), br#"{"a":1}"#, None), None);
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
    let first = (
        page(200, &["2026-01-03T00:00:00Z"]),
        Reach {
            back: false,
            pages: 4,
        },
    );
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
    let reach = Reach {
        back: true,
        pages: 2,
    };
    let read = read_through(
        &http,
        (first, reach),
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
    let unread = Response {
        status: 200,
        headers: Vec::new(),
        body: b"not json".to_vec(),
    };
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
        HttpError::TimedOut.to_string()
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
    let reach = Reach {
        back: true,
        pages: 2,
    };
    let read = read_through(&http, (first, reach), since, &naming).unwrap();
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
