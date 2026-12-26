//! Email through Postmark and Resend, which take a message's parts: each
//! part's request as each takes it, to its own host alone, each answer read
//! back into what the ledger records, Resend's Message-ID read back for a
//! later part to reply to, and what the doctor's probe asks and makes of it.

use herald_core::{Delivery, Entry, Facts, Record, Sent, State, Step, Waits};
use herald_dest_email::{Email, Postmark, Resend};
use herald_kinds::{Probe, Reach, Signing};
use herald_ports::{Base, Unread};
use herald_testing::{FakeSigner, ScriptedHttp};
use lunarlight_http::Response;
use lunarlight_http::{Method, Request, UnansweredKind};
use lunarlight_mail::vendors::{POSTMARK_API as POSTMARK_URL, RESEND_API as RESEND_URL};
use lunarlight_mail::{Mailbox, Message, MessageId, Recipients};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use crate::common::{
    announced, answer, body, email_through, header, json, now, probed, sent, undeclared_by,
};

fn postmark() -> Postmark {
    Postmark::new(
        POSTMARK_URL,
        Secret::named("POSTMARK_SERVER_TOKEN", "p".repeat(36)),
    )
}

fn resend() -> Resend {
    Resend::new(RESEND_URL, Secret::named("RESEND_API_KEY", "r".repeat(36)))
}

fn sent_after(email: &Email, http: &ScriptedHttp, step: &Step, thread: Option<&str>) -> Sent {
    let announcement = announced();
    let mut entry = Entry::new(announcement.key);
    entry.records.push(Record {
        step: Step::Chunk(1),
        state: State::Landed {
            facts: Facts {
                message: Some("e-0".to_owned()),
                thread: Some("<other@example.org>".to_owned()),
                permalink: None,
            },
        },
    });
    entry.records.push(Record {
        step: Step::Post,
        state: State::Landed {
            facts: Facts {
                message: Some("e-1".to_owned()),
                thread: thread.map(str::to_owned),
                permalink: None,
            },
        },
    });
    pollster::block_on(Reach::send(
        email,
        http,
        Signing {
            streams: &herald_ports::Unstreamed,
            signer: &FakeSigner,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: None,
        },
        step,
        &announcement,
        &Delivery::default(),
        &entry,
    ))
    .unwrap()
}

fn sent_body(request: &Request) -> Value {
    serde_json::from_str(&body(request)).unwrap()
}

fn landed(message: Option<&str>, thread: Option<&str>) -> Sent {
    Sent::Landed(Facts {
        message: message.map(str::to_owned),
        thread: thread.map(str::to_owned),
        permalink: None,
    })
}

#[test]
fn postmark_is_sent_each_part_s_fields_with_tracking_off_and_its_token_by_name() {
    let email = email_through(postmark());
    let http = ScriptedHttp::new(vec![json(
        200,
        &json!({ "MessageID": "m-1", "ErrorCode": 0 }),
    )]);
    assert_eq!(sent(&email, &http, &Step::Post), landed(Some("m-1"), None));
    let requests = http.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url.redacted(), "https://api.postmarkapp.com/email");
    assert_eq!(
        header(request, "X-Postmark-Server-Token").as_deref(),
        Some("[REDACTED:POSTMARK_SERVER_TOKEN]")
    );
    assert_eq!(
        header(request, "Accept").as_deref(),
        Some("application/json")
    );
    assert_eq!(
        header(request, "Content-Type").as_deref(),
        Some("application/json")
    );
    assert_eq!(
        sent_body(request),
        json!({
            "From": "\"herald\" <releases@example.org>",
            "To": "\"Team\" <team@example.org>, ops@example.org",
            "Cc": "lead@example.org",
            "Bcc": "hidden@example.org",
            "Subject": announced().title.plain(),
            "TextBody": "Added the gate",
            "Headers": [{ "Name": "Auto-Submitted", "Value": "auto-generated" }],
            "TrackOpens": false,
            "TrackLinks": "None",
        })
    );
}

#[test]
fn postmark_threads_no_later_part_and_sends_its_stream_html_and_reply_to_where_given() {
    let letter_parts = replied();
    let request = postmark_request(
        &postmark().streaming(Some("broadcast".to_owned())),
        &letter_parts,
    );
    let written = sent_body(&request);
    assert_eq!(
        (
            &written["HtmlBody"],
            &written["ReplyTo"],
            &written["MessageStream"],
            written.get("Cc"),
            written.get("Bcc"),
        ),
        (
            &json!("<p>a</p>"),
            &json!("replies@example.org"),
            &json!("broadcast"),
            None,
            None,
        )
    );
    let email = email_through(postmark());
    let http = ScriptedHttp::new(vec![json(200, &json!({ "MessageID": "m-2" }))]);
    assert_eq!(
        sent_after(&email, &http, &Step::Chunk(1), None),
        landed(Some("m-2"), None)
    );
    let chunk = sent_body(&http.requests()[0]);
    assert_eq!(chunk["TextBody"], json!("more"));
    assert_eq!(
        chunk["Headers"],
        json!([{ "Name": "Auto-Submitted", "Value": "auto-generated" }])
    );
}

#[test]
fn postmark_s_refusal_names_its_error_code_and_a_limit_asks_for_a_wait() {
    let email = email_through(postmark());
    let refused = |said: Value| {
        let http = ScriptedHttp::new(vec![json(422, &said)]);
        match sent(&email, &http, &Step::Post) {
            Sent::Refused(why) => why,
            other => panic!("{other:?}"),
        }
    };
    assert!(
        refused(json!({ "ErrorCode": 300, "Message": "Invalid email request" }))
            .starts_with("Postmark refused it with 422: error code 300")
    );
    assert!(refused(json!({ "Message": "no code" })).starts_with("Postmark refused it with 422"));
    assert!(!refused(json!({ "Message": "no code" })).contains("no code"));
    let http = ScriptedHttp::new(vec![answer(429, &[("Retry-After", "30")], "")]);
    assert!(matches!(
        sent(&email, &http, &Step::Post),
        Sent::RetryAfter(_)
    ));
    let declines = |status, said: &Value| email.declines(&json(status, said));
    assert!(declines(422, &json!({ "ErrorCode": 300, "Message": "x" })));
    assert!(!declines(422, &json!({ "Message": "x" })));
    assert!(!email.declines(&answer(422, &[], "{\"ErrorCode\":300}")));
}

#[test]
fn postmark_s_probe_reads_whether_it_takes_the_token_and_the_server_delivers() {
    let email = email_through(postmark());
    let (probes, requests) = probed(
        &email,
        vec![json(
            200,
            &json!({ "DeliveryType": "Live", "ApiTokens": ["kept"] }),
        )],
    );
    assert_eq!(probes, [Probe::Taken]);
    assert_eq!(requests[0].method, Method::Get);
    assert_eq!(
        requests[0].url.redacted(),
        "https://api.postmarkapp.com/server"
    );
    assert_eq!(
        header(&requests[0], "X-Postmark-Server-Token").as_deref(),
        Some("[REDACTED:POSTMARK_SERVER_TOKEN]")
    );
    let (sandbox, _) = probed(
        &email,
        vec![json(200, &json!({ "DeliveryType": "Sandbox" }))],
    );
    assert_eq!(
        sandbox,
        [
            Probe::Taken,
            Probe::Route {
                key: None,
                why: "the Postmark server is a sandbox, which delivers no message".to_owned(),
            },
        ]
    );
    let (untaken, _) = probed(&email, vec![json(401, &json!({ "ErrorCode": 10 }))]);
    assert_eq!(
        untaken,
        [Probe::Credential(
            "Postmark does not take its server token, answering 401".to_owned()
        )]
    );
    let (unwell, _) = probed(&email, vec![answer(500, &[], "")]);
    assert_eq!(
        unwell,
        [Probe::Credential(
            "Postmark could not be asked, answering 500".to_owned()
        )]
    );
    let (unreached, _) = probed(&email, Vec::new());
    assert!(
        matches!(&unreached[..], [Probe::Credential(why)] if why.starts_with("Postmark could not be asked: "))
    );
}

#[test]
fn resend_is_sent_each_part_s_fields_once_by_key_and_its_message_id_read_back_as_the_thread() {
    let email = email_through(resend());
    let http = ScriptedHttp::new(vec![
        json(200, &json!({ "id": "e-1" })),
        json(
            200,
            &json!({ "id": "e-1", "message_id": "<a1@example.org>" }),
        ),
    ]);
    assert_eq!(
        sent(&email, &http, &Step::Post),
        landed(Some("e-1"), Some("<a1@example.org>"))
    );
    let requests = http.requests();
    assert_eq!(requests.len(), 2);
    let post = &requests[0];
    assert_eq!(
        (post.method, post.url.redacted()),
        (Method::Post, "https://api.resend.com/emails".to_owned())
    );
    assert_eq!(
        header(post, "Authorization").as_deref(),
        Some("Bearer [REDACTED:RESEND_API_KEY]")
    );
    assert_eq!(
        header(post, "Idempotency-Key"),
        Some(format!("{}.0.0", announced().marks.announcement))
    );
    assert_eq!(
        sent_body(post),
        json!({
            "from": "\"herald\" <releases@example.org>",
            "to": ["\"Team\" <team@example.org>", "ops@example.org"],
            "cc": ["lead@example.org"],
            "bcc": ["hidden@example.org"],
            "subject": announced().title.plain(),
            "text": "Added the gate",
            "headers": { "Auto-Submitted": "auto-generated" },
        })
    );
    let read = &requests[1];
    assert_eq!(
        (read.method, read.url.redacted()),
        (Method::Get, "https://api.resend.com/emails/e-1".to_owned())
    );
    assert_eq!(
        header(read, "Authorization").as_deref(),
        Some("Bearer [REDACTED:RESEND_API_KEY]")
    );
}

#[test]
fn a_later_resend_part_replies_to_the_first_s_message_id_and_none_where_it_was_not_read() {
    let email = email_through(resend());
    let http = ScriptedHttp::new(vec![
        json(200, &json!({ "id": "e-2" })),
        json(200, &json!({ "message_id": "<a2@example.org>" })),
    ]);
    assert_eq!(
        sent_after(&email, &http, &Step::Chunk(1), Some("<a1@example.org>")),
        landed(Some("e-2"), Some("<a2@example.org>"))
    );
    let chunk = &http.requests()[0];
    assert_eq!(
        header(chunk, "Idempotency-Key"),
        Some(format!("{}.1.0", announced().marks.announcement))
    );
    assert_eq!(
        sent_body(chunk)["headers"],
        json!({
            "Auto-Submitted": "auto-generated",
            "In-Reply-To": "<a1@example.org>",
            "References": "<a1@example.org>",
        })
    );
    let http = ScriptedHttp::new(vec![
        json(200, &json!({ "id": "e-2" })),
        json(200, &json!({ "message_id": "a2@example.org" })),
    ]);
    assert_eq!(
        sent_after(&email, &http, &Step::Chunk(1), Some("a1@example.org")),
        landed(Some("e-2"), Some("<a2@example.org>"))
    );
    assert_eq!(
        sent_body(&http.requests()[0])["headers"]["In-Reply-To"],
        json!("<a1@example.org>")
    );
    for (thread, read) in [
        (None, json(500, &json!({}))),
        (None, json(200, &json!({ "message_id": "<a2>" }))),
        (Some("<a 1@example.org>"), json(200, &json!({}))),
    ] {
        let http = ScriptedHttp::new(vec![json(200, &json!({ "id": "e-2" })), read]);
        assert_eq!(
            sent_after(&email, &http, &Step::Chunk(1), thread),
            landed(Some("e-2"), None)
        );
        assert_eq!(
            sent_body(&http.requests()[0])["headers"],
            json!({ "Auto-Submitted": "auto-generated" })
        );
    }
    let http = ScriptedHttp::new(vec![json(200, &json!({ "id": "e-1" }))]);
    sent_after(&email, &http, &Step::Post, Some("<a0@example.org>"));
    assert_eq!(
        sent_body(&http.requests()[0])["headers"],
        json!({ "Auto-Submitted": "auto-generated" })
    );
    let http = ScriptedHttp::new(vec![
        json(200, &json!({ "id": "e/2" })),
        json(200, &json!({ "message_id": null })),
    ]);
    assert_eq!(sent(&email, &http, &Step::Post), landed(Some("e/2"), None));
    assert_eq!(
        http.asked()[1].0,
        "https://api.resend.com/emails/e%2F2".to_owned()
    );
    let http = ScriptedHttp::new(vec![json(200, &json!({ "id": ".." }))]);
    assert_eq!(sent(&email, &http, &Step::Post), landed(Some(".."), None));
    assert_eq!(http.requests().len(), 1);
    let http = ScriptedHttp::new(vec![json(200, &json!({}))]);
    assert_eq!(sent(&email, &http, &Step::Post), landed(None, None));
    assert_eq!(http.requests().len(), 1);
    let http = ScriptedHttp::new(vec![json(200, &json!({ "id": "e-3" }))]);
    assert_eq!(sent(&email, &http, &Step::Post), landed(Some("e-3"), None));
}

#[test]
fn resend_s_request_carries_html_and_reply_to_and_no_key_it_cannot_take() {
    let letter_parts = replied();
    let request = resend_request(&letter_parts, "k");
    let written = sent_body(&request);
    assert_eq!(
        (
            &written["html"],
            &written["reply_to"],
            written.get("cc"),
            written.get("bcc")
        ),
        (
            &json!("<p>a</p>"),
            &json!("replies@example.org"),
            None,
            None
        )
    );
    assert_eq!(header(&request, "Idempotency-Key").as_deref(), Some("k"));
    for key in [String::new(), "k".repeat(256)] {
        assert_eq!(
            header(&resend_request(&letter_parts, &key), "Idempotency-Key"),
            None
        );
    }
    assert_eq!(
        header(
            &resend_request(&letter_parts, &"k".repeat(255)),
            "Idempotency-Key"
        )
        .map(|key| key.len()),
        Some(255)
    );
}

#[test]
fn resend_s_refusal_names_its_error_and_a_limit_asks_for_a_wait() {
    let email = email_through(resend());
    let refused = |said: Value| {
        let http = ScriptedHttp::new(vec![json(422, &said)]);
        match sent(&email, &http, &Step::Post) {
            Sent::Refused(why) => why,
            other => panic!("{other:?}"),
        }
    };
    assert!(
        refused(json!({ "name": "validation_error", "message": "x" }))
            .starts_with("Resend refused it with 422: validation_error")
    );
    assert!(!refused(json!({ "name": "a b" })).contains("a b"));
    let http = ScriptedHttp::new(vec![answer(429, &[("Retry-After", "30")], "")]);
    assert!(matches!(
        sent(&email, &http, &Step::Post),
        Sent::RetryAfter(_)
    ));
    assert!(email.declines(&json(422, &json!({ "name": "validation_error" }))));
    assert!(!email.declines(&json(422, &json!({ "message": "x" }))));
    assert!(!email.declines(&answer(422, &[], "{\"name\":\"x\"}")));
}

#[test]
fn a_request_resend_is_still_carrying_out_for_its_key_waits_out_an_outage() {
    let email = email_through(resend());
    let http = ScriptedHttp::new(vec![json(
        409,
        &json!({ "name": "concurrent_idempotent_requests" }),
    )]);
    assert_eq!(
        sent(&email, &http, &Step::Post),
        Sent::RetryAfter(Waits::DEFAULT.outage)
    );
}

#[test]
fn postmark_is_sent_no_empty_text_beside_html() {
    let message = Message::new(
        mailbox("releases@example.org"),
        Recipients::new(vec![mailbox("team@example.org")], Vec::new(), Vec::new()).unwrap(),
        MessageId::new("a", "example.org").unwrap(),
        now(),
    )
    .subject("a subject")
    .text("")
    .html("<p>a</p>");
    let written = sent_body(&postmark_request(&postmark(), &message));
    assert_eq!(
        (written.get("TextBody"), &written["HtmlBody"]),
        (None, &json!("<p>a</p>"))
    );
}

#[test]
fn resend_s_probe_lists_domains_and_says_a_sending_key_may_only_send() {
    let email = email_through(resend());
    let (probes, requests) = probed(&email, vec![json(200, &json!({ "data": [] }))]);
    assert_eq!(probes, [Probe::Taken]);
    assert_eq!(
        (requests[0].method, requests[0].url.redacted()),
        (Method::Get, "https://api.resend.com/domains".to_owned())
    );
    let (restricted, _) = probed(
        &email,
        vec![json(401, &json!({ "name": "restricted_api_key" }))],
    );
    assert!(
        matches!(&restricted[..], [Probe::Said(why)] if why.starts_with("Resend does not let its key list domains, answering 401"))
    );
    let (untaken, _) = probed(
        &email,
        vec![json(403, &json!({ "name": "validation_error" }))],
    );
    assert_eq!(
        untaken,
        [Probe::Credential(
            "Resend does not take its API key, answering 403".to_owned()
        )]
    );
    let (unwell, _) = probed(&email, vec![answer(500, &[], "")]);
    assert_eq!(
        unwell,
        [Probe::Credential(
            "Resend could not be asked, answering 500".to_owned()
        )]
    );
    let (unreached, _) = probed(&email, Vec::new());
    assert!(
        matches!(&unreached[..], [Probe::Credential(why)] if why.starts_with("Resend could not be asked: "))
    );
}

#[test]
fn each_reaches_its_own_host_alone() {
    assert_eq!(email_through(postmark()).base(), Base::At(POSTMARK_URL));
    assert_eq!(email_through(resend()).base(), Base::At(RESEND_URL));
}

#[test]
fn a_parent_is_named_only_by_a_message_id_of_a_dot_atom_at_a_host_name() {
    let parental = |id: &str| MessageId::parse(id).is_ok();
    assert!(parental("<a@b>"));
    assert!(parental("a@b"));
    let left = "a".repeat(960 - 2);
    assert!(parental(&format!("<{left}@b>")));
    assert!(!parental(&format!("<{left}a@b>")));
    for id in [
        "<>",
        "a@b>",
        "<a@b",
        "<a b@c>",
        "<a\r\nb@c>",
        "",
        "<é@b>",
        &format!("<{}>", "a".repeat(898)),
        "<a@-b>",
    ] {
        assert!(!parental(id), "{id:?}");
    }
}

#[test]
fn a_transport_error_on_a_first_part_is_said_as_it_is() {
    let email = email_through(resend());
    let announcement = announced();
    let entry = Entry::new(announcement.key);
    let http = ScriptedHttp::new(Vec::new());
    let sent = pollster::block_on(Reach::send(
        &email,
        &http,
        Signing {
            streams: &herald_ports::Unstreamed,
            signer: &FakeSigner,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: None,
        },
        &Step::Post,
        &announcement,
        &Delivery::default(),
        &entry,
    ));
    assert!(
        matches!(&sent, Err(Unread::Unanswered(error)) if error.unanswered() == UnansweredKind::TimedOut)
    );
}

fn mailbox(text: &str) -> Mailbox {
    Mailbox::parse(text).unwrap()
}

/// A message with HTML and a reply address, to `to` alone.
fn replied() -> Message {
    let to = Recipients::new(vec![mailbox("team@example.org")], Vec::new(), Vec::new()).unwrap();
    Message::new(
        mailbox("releases@example.org"),
        to,
        MessageId::new("a", "example.org").unwrap(),
        now(),
    )
    .subject("a subject")
    .text("a text")
    .html("<p>a</p>")
    .reply_to(mailbox("replies@example.org"))
}

/// The one request `send` makes, its answer `answer`.
fn requested(
    send: impl FnOnce(&ScriptedHttp) -> Result<Sent, Unread>,
    answer: Response,
) -> Request {
    let http = ScriptedHttp::new(vec![answer]);
    send(&http).unwrap();
    http.requests().remove(0)
}

fn postmark_request(postmark: &Postmark, message: &Message) -> Request {
    requested(
        |http| pollster::block_on(postmark.send(http, message, Waits::DEFAULT)),
        json(200, &json!({})),
    )
}

fn resend_request(message: &Message, key: &str) -> Request {
    requested(
        |http| pollster::block_on(resend().send(http, (message, key), Waits::DEFAULT)),
        json(200, &json!({})),
    )
}

#[test]
fn resend_s_probe_says_where_the_sending_domain_tracks_opens_or_clicks() {
    let email = email_through(resend());
    let listing = |open: bool, click: bool| {
        json!({ "data": [
            { "name": "example.com", "open_tracking": true, "click_tracking": true },
            { "name": "Example.org", "open_tracking": open, "click_tracking": click },
        ] })
    };
    for (open, click, tracked) in [
        (true, true, Some("opens and clicks")),
        (true, false, Some("opens")),
        (false, true, Some("clicks")),
        (false, false, None),
    ] {
        let (probes, _) = probed(&email, vec![json(200, &listing(open, click))]);
        let said = tracked.map(|tracked| {
            Probe::Said(format!(
                "Resend tracks the {tracked} of every message sent from example.org, a setting of the domain that no message can turn off; turn it off in the domain's settings at Resend"
            ))
        });
        assert_eq!(
            probes,
            [Probe::Taken].into_iter().chain(said).collect::<Vec<_>>()
        );
    }
    let (unlisted, _) = probed(
        &email,
        vec![json(
            200,
            &json!({ "data": [{ "name": "example.com", "open_tracking": true }] }),
        )],
    );
    assert_eq!(unlisted, [Probe::Taken]);
}

#[test]
fn postmark_s_and_resend_s_sends_reads_and_doctor_s_reads_are_declared() {
    for (transport, email, answers) in [
        (
            "postmark",
            email_through(postmark()),
            vec![json(200, &json!({ "MessageID": "m-1", "ErrorCode": 0 }))],
        ),
        (
            "resend",
            email_through(resend()),
            vec![
                json(200, &json!({ "id": "e-1" })),
                json(
                    200,
                    &json!({ "id": "e-1", "message_id": "<a1@example.org>" }),
                ),
            ],
        ),
    ] {
        let http = ScriptedHttp::new(answers);
        assert!(
            matches!(sent(&email, &http, &Step::Post), Sent::Landed(_)),
            "{transport}"
        );
        let (_, read) = probed(&email, Vec::new());
        let requests = [http.requests(), read].concat();
        assert_eq!(
            requests.len(),
            if transport == "resend" { 3 } else { 2 },
            "{transport}"
        );
        assert_eq!(
            undeclared_by(&requests, &[("transport", transport)]),
            Vec::<String>::new(),
            "{transport}"
        );
    }
}
