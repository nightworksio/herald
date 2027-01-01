//! What a Mastodon server is asked and what its answers say: a status sent
//! as herald writes it and under herald's own key, and each answer read
//! without taking a status that landed for a refusal.

use herald_core::{Announcement, Delivery, Entry, Facts, Sent, Step, Text, Title, Waits};
use herald_dest_fediverse::{Mastodon, MastodonMarkers, RouteOptions, Visibility};
use herald_kinds::{Audience, Probe, Probing, Reach, Recorded};
use herald_ports::{Markers, MarkersError};
use herald_testing::ScriptedHttp;
use herald_testing::sample::{announcement, marker};
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::{Headers, Request, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

const SERVER: &str = "https://mastodon.example";
const TOKEN: &str = "t0ken-of-the-account";
/// How many statuses a page holds.
const PAGE: usize = 40;

fn on(server: &str, token: &str, route: RouteOptions) -> Mastodon {
    Mastodon::new(server, Secret::named("HERALD_MASTODON_TOKEN", token), route)
}

fn mastodon() -> Mastodon {
    on(SERVER, TOKEN, RouteOptions::default())
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body.as_bytes().to_vec())
}

fn heading(status: u16, headers: &[(&str, &str)]) -> Response {
    let named = Headers::received(headers.iter().copied());
    Response::new(status, named, b"{}".to_vec())
}

fn sent(id: &str) -> Facts {
    Facts {
        message: Some(id.to_owned()),
        ..Facts::default()
    }
}

fn posted(id: &str) -> Entry {
    Entry::new(announcement().key).landed(Step::Post, sent(id))
}

fn edit(part: u32) -> Step {
    Step::Edit {
        revision: "r2".to_owned(),
        part,
    }
}

fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers
        .get(name)
        .map(|value| value.expose().to_string())
}

fn body(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

/// What `step` against an entry whose post is `1` comes to where the server
/// answers `response`.
fn answered(mastodon: &Mastodon, step: &Step, response: Response) -> Sent {
    let http = ScriptedHttp::new(vec![response]);
    let sent =
        pollster::block_on(mastodon.send(&http, step, &announcement(), &posted("1"))).unwrap();
    assert_eq!(http.asked().len(), 1);
    sent
}

fn read_back(
    mastodon: &Mastodon,
    answers: Vec<Response>,
) -> (Result<Option<Entry>, MarkersError>, Vec<String>) {
    let http = ScriptedHttp::new(answers);
    let read = pollster::block_on(
        MastodonMarkers::new(mastodon, &http).entry(&announcement().key, &marker()),
    );
    let asked = http.asked().into_iter().map(|(url, _)| url).collect();
    (read, asked)
}

fn account() -> Response {
    answer(200, r#"{"id":"7"}"#)
}

fn status(id: &str, content: &str) -> Value {
    json!({ "id": id, "content": content, "account": { "id": "7" } })
}

fn link(url: &str) -> String {
    format!("<a href=\"{url}\" rel=\"nofollow\">a link</a>")
}

fn marked() -> String {
    link(&announcement().marks.on("https://a.example/v1"))
}

fn page(statuses: &[Value]) -> Response {
    answer(200, &json!(statuses).to_string())
}

#[test]
fn a_status_sent_again_carries_the_ledger_s_own_key_byte_for_byte() {
    let fresh = Entry::new(announcement().key);
    let request =
        |step: &Step, entry: &Entry| mastodon().request(step, &announcement(), entry).unwrap();
    let key = announcement().key.to_string();
    let first = request(&Step::Post, &fresh);
    assert_eq!(header(&first, "Idempotency-Key"), Some(key.clone()));
    assert_eq!(key, fresh.post_token());
    assert_eq!(key.len(), 64);
    let posted = posted("1");
    assert_eq!(
        header(&request(&Step::Post, &posted), "Idempotency-Key"),
        Some(posted.post_token())
    );
    let reply = request(&Step::Chunk(1), &posted);
    assert_eq!(
        header(&reply, "Idempotency-Key"),
        Some(posted.chunk_token(1))
    );
    assert_eq!(posted.chunk_token(1), format!("{key}.1"));
    for step in [edit(0), Step::Delete(0)] {
        assert_eq!(header(&request(&step, &posted), "Idempotency-Key"), None);
    }
}

#[test]
fn a_status_reads_as_herald_wrote_it_whatever_it_holds_and_however_long_it_is() {
    let text = "a * b _c_ <d> & e: f \\ g `h` ~i~ [j](k) ⚠️\n\nhttps://a.example/?x=1&y=2#z ";
    let long = "⚠️ breaking ".repeat(2_000);
    let told = Announcement {
        title: Title::new("v2  <b>&*_:\\"),
        parts: vec![
            Text::from_parts(text.to_owned(), None),
            Text::from_parts(long.clone(), None),
        ],
        link: Some("HTTPS://a.example/é?x=1&y=<2>#notes".to_owned()),
        ..announcement()
    };
    let marks = "#herald-b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6.a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5";
    let whole = format!("v2  <b>&*_:\\\n\n{text}\n\nHTTPS://a.example/é?x=1&y=<2>{marks}");
    let request = |step: &Step| mastodon().request(step, &told, &posted("1")).unwrap();
    for step in [Step::Post, edit(0)] {
        assert_eq!(body(&request(&step))["status"], whole, "{step:?}");
    }
    assert_eq!(body(&request(&Step::Chunk(1)))["status"], long);
}

#[test]
fn an_edit_says_the_text_the_language_and_the_warning_as_they_are_written_and_nothing_else() {
    let route = RouteOptions {
        language: Some("en".to_owned()),
        content_warning: Some("release  notes\n".to_owned()),
        visibility: Visibility::Private,
        ..RouteOptions::default()
    };
    let asked = |route: RouteOptions, step: &Step| {
        body(
            &on(SERVER, TOKEN, route)
                .request(
                    step,
                    &announcement(),
                    &posted("1").landed(Step::Chunk(1), sent("2")),
                )
                .unwrap(),
        )
    };
    assert_eq!(
        asked(route.clone(), &edit(1)),
        json!({ "status": "- the gate", "language": "en", "spoiler_text": "release  notes\n" })
    );
    assert_eq!(
        asked(RouteOptions::default(), &edit(1)),
        json!({ "status": "- the gate" })
    );
    assert_eq!(
        asked(route, &Step::Chunk(1)),
        json!({
            "status": "- the gate",
            "language": "en",
            "spoiler_text": "release  notes\n",
            "visibility": "private",
            "in_reply_to_id": "1",
        })
    );
}

#[test]
fn a_status_the_server_took_lands_with_the_id_it_gives_whatever_else_it_says() {
    for (said, facts) in [
        (r#"{"id":"9xK-_a"}"#, sent("9xK-_a")),
        (r#"{"id":"1.2/3"}"#, sent("1.2/3")),
        (r#"{"id":"1","id":"2"}"#, sent("2")),
        (
            r#"{"id":"1","url":"https://bücher.example/@h/1","pleroma":{"local":true}}"#,
            Facts {
                permalink: Some("https://bücher.example/@h/1".to_owned()),
                ..sent("1")
            },
        ),
    ] {
        for step in [Step::Post, Step::Chunk(1), edit(0)] {
            assert_eq!(
                answered(&mastodon(), &step, answer(200, said)),
                Sent::Landed(facts.clone()),
                "{said} {step:?}"
            );
        }
    }
}

#[test]
fn a_deletion_is_done_where_the_server_took_it_or_the_status_is_gone() {
    for response in [
        answer(200, r#"{"id":"1"}"#),
        answer(200, "{}"),
        answer(404, r#"{"error":"Record not found"}"#),
        answer(410, ""),
    ] {
        let status = response.status;
        assert_eq!(
            answered(&mastodon(), &Step::Delete(0), response),
            Sent::Landed(Facts::default()),
            "{status}"
        );
    }
    assert_eq!(
        answered(
            &mastodon(),
            &Step::Delete(0),
            answer(403, r#"{"error":"This action is not allowed"}"#)
        ),
        Sent::Refused("Mastodon refused it with 403: This action is not allowed; check what herald's credential is allowed to do there".to_owned())
    );
    assert_eq!(
        answered(&mastodon(), &edit(0), answer(404, r#"{"error":"Record not found"}"#)),
        Sent::Refused("Mastodon refused it with 404: Record not found; check the names and ids the config gives".to_owned())
    );
}

#[test]
fn a_deletion_names_the_account_and_herald_and_sends_nothing_more() {
    let request = mastodon()
        .request(&Step::Delete(0), &announcement(), &posted("1"))
        .unwrap();
    assert_eq!(request.method.as_str(), "DELETE");
    assert_eq!(
        request.url.expose().as_str(),
        "https://mastodon.example/api/v1/statuses/1"
    );
    assert_eq!(
        header(&request, "Authorization"),
        Some(format!("Bearer {TOKEN}"))
    );
    assert_eq!(
        header(&request, "User-Agent"),
        Some(herald_core::itself::USER_AGENT.to_owned())
    );
    assert_eq!(request.body.len(), 0);
}

#[test]
fn a_wait_is_the_one_the_server_names_first_and_else_the_config_s() {
    let waits = Waits {
        outage: SignedDuration::from_secs(40),
        limited: SignedDuration::from_secs(900),
    };
    let mastodon = mastodon().waiting(waits);
    let date = ("date", "Sat, 31 Oct 2026 12:03:30 GMT");
    let reset = ("x-ratelimit-reset", "2026-10-31T12:05:00.000Z");
    let after = ("retry-after", "7");
    let none_left = ("x-ratelimit-remaining", "0");
    for (status, headers, wait) in [
        (429, vec![date, reset, after], 7),
        (429, vec![date, reset], 90),
        (429, vec![], 900),
        (500, vec![], 40),
        (502, vec![after], 7),
        (503, vec![date, reset], 90),
        (501, vec![after], 40),
        (408, vec![], 40),
        (403, vec![after], 7),
        (403, vec![none_left], 900),
    ] {
        for step in [Step::Post, edit(0), Step::Delete(0)] {
            assert_eq!(
                answered(&mastodon, &step, heading(status, &headers)),
                Sent::RetryAfter(SignedDuration::from_secs(wait)),
                "{status} {headers:?} {step:?}"
            );
        }
    }
}

#[test]
fn a_refusal_says_no_credential_the_server_repeats_and_no_more_than_a_sentence_or_two() {
    let said = answered(
        &mastodon(),
        &Step::Post,
        answer(
            422,
            r#"{"error":"Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123456789 is no scope"}"#,
        ),
    );
    let Sent::Refused(said) = said else {
        panic!("{said:?}");
    };
    assert!(!said.contains("abcdefghij"), "{said}");
    let long = "é".repeat(500);
    assert_eq!(
        answered(
            &mastodon(),
            &Step::Post,
            answer(422, &json!({ "error": long }).to_string())
        ),
        Sent::Refused(format!("Mastodon refused it with 422: {}", "é".repeat(200)))
    );
    assert_eq!(
        answered(&mastodon(), &Step::Post, answer(422, "no such page")),
        Sent::Refused("Mastodon refused it with 422: no such page".to_owned())
    );
}

#[test]
fn an_id_longer_than_a_server_gives_is_no_status() {
    for (long, taken) in [(255, true), (256, false)] {
        let entry = posted(&"a".repeat(long));
        for step in [edit(0), Step::Delete(0)] {
            assert_eq!(
                mastodon().request(&step, &announcement(), &entry).is_ok(),
                taken,
                "{long} {step:?}"
            );
        }
    }
}

fn probed(mastodon: &Mastodon, http: &ScriptedHttp) -> Vec<Probe> {
    pollster::block_on(mastodon.probe(
        http,
        &Delivery::default(),
        Probing {
            streams: &herald_ports::Unstreamed,
            signer: &herald_testing::FakeSigner,
            recorded: Recorded::Kept,
            now: Timestamp::UNIX_EPOCH,
            clock: &herald_testing::FakeClock::at(Timestamp::UNIX_EPOCH),
            timer: None,
        },
    ))
}

#[test]
fn a_server_or_a_token_no_request_may_name_is_refused_before_anything_is_asked() {
    let url = "Mastodon: the URL is not https, or plain http to this machine, or has a login or a fragment";
    let credential = "Mastodon: the credential is empty, or holds a character its header cannot carry as it is written";
    for (server, token, why) in [
        ("https://h:s3cret@mastodon.example", TOKEN, url),
        ("http://mastodon.example", TOKEN, url),
        ("not a url", TOKEN, url),
        (SERVER, "", credential),
        (SERVER, "s3cret\nx", credential),
    ] {
        let mastodon = on(
            server,
            token,
            RouteOptions {
                visibility: Visibility::Private,
                ..RouteOptions::default()
            },
        );
        let http = ScriptedHttp::new(Vec::new());
        for step in [Step::Post, edit(0), Step::Delete(0)] {
            assert_eq!(
                pollster::block_on(mastodon.send(&http, &step, &announcement(), &posted("1")))
                    .unwrap(),
                Sent::Refused(why.to_owned())
            );
        }
        assert_eq!(
            read_back(&mastodon, Vec::new()),
            (
                Err(MarkersError::Unreadable {
                    reason: why.to_owned()
                }),
                Vec::new()
            )
        );
        assert_eq!(
            probed(&mastodon, &http),
            [Probe::Credential(why.to_owned())]
        );
        assert_eq!(
            pollster::block_on(mastodon.audience(&http)),
            Audience::Unread(format!(
                "the server could not be asked whether the account approves its followers: {why}"
            ))
        );
        assert_eq!(http.asked(), []);
    }
}

#[test]
fn a_server_under_a_path_or_with_a_name_past_ascii_is_asked_there() {
    for (server, written) in [
        ("https://a.example/social/", "https://a.example/social"),
        ("https://bücher.example", "https://xn--bcher-kva.example"),
    ] {
        let mastodon = on(server, TOKEN, RouteOptions::default());
        let (read, asked) = read_back(&mastodon, vec![account(), page(&[status("1", &marked())])]);
        assert_eq!(read, Ok(Some(posted("1"))));
        assert_eq!(
            asked,
            [
                format!("{written}/api/v1/accounts/verify_credentials"),
                format!("{written}/api/v1/accounts/7/statuses?limit=40&exclude_reblogs=true"),
            ]
        );
        let request = |step: &Step| {
            let request = mastodon
                .request(step, &announcement(), &posted("1"))
                .unwrap();
            request.url.expose().to_string()
        };
        assert_eq!(
            request(&Step::Delete(0)),
            format!("{written}/api/v1/statuses/1")
        );
        assert_eq!(
            request(&edit(0)),
            format!("{}/api/v1/statuses/1", server.trim_end_matches('/'))
        );
    }
}

#[test]
fn a_status_is_found_by_its_own_link_where_its_text_links_to_another_announcement() {
    let other = link(&format!(
        "https://a.example/v0#herald-{}.{}",
        "b6".repeat(32),
        "0c".repeat(32)
    ));
    let content = format!("<p>after {other}</p><p>{}</p>", marked());
    let (read, _) = read_back(
        &mastodon(),
        vec![
            account(),
            page(&[status("2", &other), status("1", &content)]),
        ],
    );
    assert_eq!(read, Ok(Some(posted("1"))));
}

#[test]
fn a_status_whose_text_links_to_the_announcement_is_not_taken_for_it() {
    let own = link(&format!(
        "https://a.example/v2#herald-{}.{}",
        "b6".repeat(32),
        "0c".repeat(32)
    ));
    let telling = status("3", &format!("<p>after {}</p><p>{own}</p>", marked()));
    let mut reply = status("2", &marked());
    reply["in_reply_to_id"] = json!("3");
    let answers = |statuses: &[Value]| vec![account(), page(statuses)];
    let (read, _) = read_back(&mastodon(), answers(&[telling.clone(), reply.clone()]));
    assert_eq!(read, Ok(None));
    let unlinked = status("0", "<p>no link</p>");
    let post = status("1", &marked());
    let (read, _) = read_back(&mastodon(), answers(&[telling, reply, unlinked, post]));
    assert_eq!(read, Ok(Some(posted("1"))));
}

#[test]
fn a_status_someone_else_wrote_is_not_taken_for_the_post_or_its_reply() {
    let mut theirs = status("3", &marked());
    theirs["account"]["id"] = json!("8");
    let mut reply = status("4", "");
    reply["in_reply_to_id"] = json!("1");
    let mut their_reply = reply.clone();
    their_reply["id"] = json!("5");
    their_reply["account"]["id"] = json!("8");
    let (read, _) = read_back(
        &mastodon(),
        vec![
            account(),
            page(&[theirs.clone(), their_reply, reply, status("1", &marked())]),
        ],
    );
    assert_eq!(
        read,
        Ok(Some(posted("1").landed(Step::Chunk(1), sent("4"))))
    );
    let (read, _) = read_back(&mastodon(), vec![account(), page(&[theirs])]);
    assert_eq!(read, Ok(None));
}

#[test]
fn a_reply_to_itself_is_read_back_no_more_than_once_for_each_status() {
    let replying = |to: &str| {
        let mut reply = status("2", "<p>more</p>");
        reply["in_reply_to_id"] = json!(to);
        reply
    };
    let statuses = [replying("2"), replying("1"), status("1", &marked())];
    let (read, _) = read_back(&mastodon(), vec![account(), page(&statuses)]);
    let chain = (1..=3).fold(posted("1"), |entry, index| {
        entry.landed(Step::Chunk(index), sent("2"))
    });
    assert_eq!(read, Ok(Some(chain)));
}

#[test]
fn a_page_holding_the_post_is_the_last_read_and_a_short_one_too() {
    let full = |first: usize, content: &str| {
        let statuses: Vec<Value> = (0..PAGE)
            .map(|at| {
                status(
                    &format!("{}", first - at),
                    if at == 3 { content } else { "" },
                )
            })
            .collect();
        page(&statuses)
    };
    let (read, asked) = read_back(
        &mastodon(),
        vec![account(), full(900, ""), full(800, &marked())],
    );
    assert_eq!(read, Ok(Some(posted("797"))));
    assert_eq!(
        asked[1..],
        [
            format!("{SERVER}/api/v1/accounts/7/statuses?limit=40&exclude_reblogs=true"),
            format!("{SERVER}/api/v1/accounts/7/statuses?limit=40&exclude_reblogs=true&max_id=861"),
        ]
    );
    let (read, asked) = read_back(&mastodon(), vec![account(), page(&[status("1", "")])]);
    assert_eq!((read, asked.len()), (Ok(None), 2));
}

#[test]
fn statuses_that_cannot_be_read_are_not_taken_for_none() {
    for said in ["{}", "<html>", r#"[{"id":"1","id":"2"}]"#] {
        let (read, _) = read_back(&mastodon(), vec![account(), answer(200, said)]);
        assert_eq!(
            read,
            Err(MarkersError::Unreadable {
                reason: "Mastodon's answer could not be read".to_owned()
            }),
            "{said}"
        );
    }
}

#[test]
fn a_server_that_allows_no_character_leaves_the_limits_unchecked() {
    let instance = |most: u32| {
        answer(
            200,
            &json!({ "configuration": { "statuses": { "max_characters": most, "characters_reserved_per_url": 23 } } }).to_string(),
        )
    };
    let says = |most| {
        let http = ScriptedHttp::new(vec![account(), instance(most)]);
        let probes = probed(&mastodon(), &http);
        assert_eq!(
            http.called(),
            [
                ("GET", "/api/v1/accounts/verify_credentials".to_owned()),
                ("GET", "/api/v2/instance".to_owned()),
            ]
        );
        probes
    };
    assert_eq!(says(500), [Probe::Taken]);
    assert_eq!(
        says(0),
        [
            Probe::Taken,
            Probe::Said("the server does not say how many characters a status holds at /api/v2/instance, so limit and link_length are not checked against it".to_owned()),
        ]
    );
}

#[test]
fn an_account_the_server_gives_no_id_is_not_private() {
    let private = on(
        SERVER,
        TOKEN,
        RouteOptions {
            visibility: Visibility::Private,
            ..RouteOptions::default()
        },
    );
    let http = ScriptedHttp::new(vec![answer(200, r#"{"locked":true}"#)]);
    assert_eq!(
        pollster::block_on(private.audience(&http)),
        Audience::Unread(
            "the server did not say whether the account approves its followers".to_owned()
        )
    );
}

#[test]
fn the_token_is_in_no_debug_output_and_no_request_shown() {
    let mastodon = mastodon();
    assert!(!format!("{mastodon:?}").contains(TOKEN));
    for step in [Step::Post, edit(0), Step::Delete(0)] {
        let request = mastodon
            .request(&step, &announcement(), &posted("1"))
            .unwrap();
        for shown in [
            format!("{request:?}"),
            herald_ports::Asking::shown(&request),
        ] {
            assert!(!shown.contains(TOKEN), "{shown}");
        }
    }
}
