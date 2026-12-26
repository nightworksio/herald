use herald_core::{Declined, ReadBack, Sent, Waits};
use herald_ports::{Learned, MarkersError, Unread};
use herald_testing::ScriptedHttp;
use jiff::SignedDuration;
use lunarlight_chat::{Account, Cursor, Found, Target};
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use pollster::block_on;
use serde_json::{Value, json};

use super::{Listed, Reading, Stopped, Untaken, settled};

const UNNAMED: &str = "no one said who the bot is";

const WAITS: Waits = Waits {
    outage: SignedDuration::from_secs(41),
    limited: SignedDuration::from_secs(43),
};

fn room() -> Target {
    Target::matrix("https://matrix.example", Secret::stand_in("TOKEN"), "!r:e").unwrap()
}

fn answer(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string().into_bytes())
}

fn whoami() -> Response {
    answer(200, &json!({ "user_id": "@bot:e" }))
}

/// A page holding the bot's message `id`, and the page after it.
fn page(id: &str, end: Option<&str>) -> Response {
    let event = json!({
        "type": "m.room.message",
        "sender": "@bot:e",
        "event_id": id,
        "origin_server_ts": 1,
        "content": { "msgtype": "m.text", "body": "a" },
    });
    answer(200, &json!({ "chunk": [event], "end": end }))
}

fn reading<'a>(
    http: &'a ScriptedHttp,
    account: &'a Learned<Account>,
    pages: u8,
) -> Reading<'a, ScriptedHttp> {
    Reading {
        http,
        waits: WAITS,
        read_back: ReadBack::new(pages).unwrap(),
        account,
        unnamed: UNNAMED,
    }
}

/// The ids read of a room answering who the bot is and then `pages`, at
/// most `most` of them, until one is `$b`.
fn read(pages: Vec<Response>, most: u8) -> Result<Vec<String>, Stopped> {
    let http = ScriptedHttp::new([vec![whoami()], pages].concat());
    let account = Learned::new();
    let reading = reading(&http, &account, most);
    let room = room();
    block_on(async {
        let bot = reading.account(&room).await?;
        let found = reading
            .messages(
                |from| room.history(&bot, from),
                |response| room.read_history(&bot, response),
                |found| found.posted().id() == Some("$b"),
            )
            .await?;
        Ok(found
            .iter()
            .filter_map(|found| found.posted().id().map(ToOwned::to_owned))
            .collect())
    })
}

#[test]
fn a_bot_is_asked_who_it_is_once() {
    let http = ScriptedHttp::new(vec![whoami()]);
    let account = Learned::new();
    let reading = reading(&http, &account, 1);
    let named = block_on(reading.account(&room())).unwrap();
    assert_eq!(account.get(), Some(&named));
    assert_eq!(block_on(reading.account(&room())).unwrap(), named);
    assert_eq!(http.asked().len(), 1);
}

#[test]
fn a_bot_no_one_names_or_that_may_not_ask_is_told_so() {
    let refused = json!({ "errcode": "M_UNKNOWN_TOKEN", "error": "no" });
    for (response, told) in [
        (answer(200, &json!({})), Sent::Refused(UNNAMED.to_owned())),
        (
            answer(401, &refused),
            Sent::Refused(
                "Matrix refused it with 401: M_UNKNOWN_TOKEN: no; check the credential herald sends, and that it has not expired"
                    .to_owned(),
            ),
        ),
        (
            answer(502, &Value::Null),
            Sent::RetryAfter(WAITS.outage),
        ),
    ] {
        let http = ScriptedHttp::new(vec![response]);
        let account = Learned::new();
        assert_eq!(
            block_on(reading(&http, &account, 1).account(&room())),
            Err(Stopped::Told(told))
        );
        assert_eq!(account.get(), None);
    }
}

#[test]
fn a_listing_is_read_until_what_is_sought_and_no_further_than_read_back() {
    let pages = || {
        vec![
            page("$a", Some("t1")),
            page("$b", Some("t2")),
            page("$c", None),
        ]
    };
    assert_eq!(read(pages(), 1).unwrap(), ["$a"]);
    assert_eq!(read(pages(), 3).unwrap(), ["$a", "$b"]);
    let last = vec![page("$a", None), page("$b", None)];
    assert_eq!(read(last, 3).unwrap(), ["$a"]);
}

#[test]
fn a_listing_that_stops_part_way_is_not_read_as_what_came_before() {
    let limited = vec![page("$a", Some("t1")), answer(429, &Value::Null)];
    assert_eq!(
        read(limited, 3),
        Err(Stopped::Told(Sent::RetryAfter(WAITS.limited)))
    );
    let unanswered = read(vec![page("$a", Some("t1"))], 3);
    assert!(
        matches!(unanswered, Err(Stopped::Unread(Unread::Unanswered(_)))),
        "{unanswered:?}"
    );
}

#[test]
fn a_listing_whose_request_cannot_be_written_asks_nothing() {
    let http = ScriptedHttp::new(Vec::new());
    let account = Learned::new();
    let unwritten = || Target::matrix("https://matrix.example", Secret::stand_in("TOKEN"), "");
    let why = unwritten().unwrap_err().to_string();
    let read = block_on(reading(&http, &account, 3).messages(
        |_| unwritten().and_then(|room| room.pins()),
        |response| {
            room().read_pins(response).map(|_| Listed {
                found: Vec::new(),
                next: None,
            })
        },
        |_| true,
    ));
    assert_eq!(read, Err(Stopped::Told(Sent::Refused(why))));
    assert_eq!(http.asked().len(), 0);
}

#[test]
fn a_page_is_what_it_holds_and_where_the_next_begins() {
    let room = room();
    let http = ScriptedHttp::new(vec![whoami()]);
    let account = Learned::new();
    let bot = block_on(reading(&http, &account, 1).account(&room)).unwrap();
    let read = room.read_history(&bot, &page("$a", Some("t1"))).unwrap();
    let found: Vec<Found> = read.found().to_vec();
    assert_eq!(found.len(), 1);
    assert_eq!(
        Listed::from(read),
        Listed {
            found,
            next: Some(Cursor::new("t1")),
        }
    );
}

#[test]
fn a_step_that_stopped_says_what_it_was_told_or_that_no_one_answered() {
    let told = Sent::RetryAfter(SignedDuration::from_secs(3));
    let unread = Unread::Larger {
        most: 1,
        status: 200,
    };
    assert_eq!(settled(Ok(told.clone())), Ok(told.clone()));
    assert_eq!(settled(Err(Stopped::Told(told.clone()))), Ok(told.clone()));
    assert_eq!(settled(Err(unread.clone().into())), Err(unread.clone()));
    assert_eq!(
        MarkersError::from(Stopped::Told(told.clone())),
        MarkersError::unlanded(told)
    );
    assert_eq!(
        MarkersError::from(Stopped::from(unread.clone())),
        MarkersError::from(unread)
    );
}

#[test]
fn a_request_that_is_not_sent_is_refused_with_why() {
    let declined = Declined::Malformed("id");
    assert_eq!(
        Stopped::from(declined),
        Stopped::Told(Sent::Refused(declined.to_string()))
    );
    assert_eq!(Untaken::from(declined), Untaken::Declined(declined));
    let error =
        Target::matrix("https://matrix.example", Secret::stand_in("TOKEN"), "").unwrap_err();
    let why = error.to_string();
    assert_eq!(
        Untaken::from(error.clone()),
        Untaken::Unwritten(why.clone())
    );
    assert_eq!(Stopped::from(error), Stopped::Told(Sent::Refused(why)));
}

#[test]
fn a_body_no_json_reads_or_a_key_no_vendor_takes_is_a_request_unwritten_and_refused_as_said() {
    let unread = serde_json::from_slice::<Value>(b"{").unwrap_err();
    let said = unread.to_string();
    assert_eq!(Untaken::from(unread), Untaken::Unwritten(said));
    let key = lunarlight_http::IdempotencyKey::new("").unwrap_err();
    let said = key.to_string();
    assert_eq!(Untaken::from(key), Untaken::Unwritten(said.clone()));
    assert_eq!(
        Sent::from(Untaken::Unwritten(said.clone())),
        Sent::Refused(said)
    );
    let declined = Declined::Missing("the message");
    assert_eq!(
        Sent::from(Untaken::Declined(declined)),
        Sent::Refused(declined.to_string())
    );
}
