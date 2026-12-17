use herald_core::{Kind, Step};
use herald_flows::{
    Against, Conversation, Previewed, Proof, Publisher, Sampling, Served, Stepped, Wire,
    preview_samples,
};
use herald_ports::Opening;
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use serde_json::json;

use super::{as_json, head, printed_wire, rendered, request_json, unrendered, wire_of};
use crate::gallery::previewed_config;

macro_rules! same {
    ($shown:expr, $expected:expr $(,)?) => {
        assert!($shown == $expected)
    };
}

fn release(destination: &str) -> (herald_config::Config, Previewed) {
    let config = previewed_config(destination).unwrap();
    let shown = preview_samples(
        &config,
        Sampling {
            kind: Some(&Kind::RELEASE),
            ..Sampling::default()
        },
    )
    .remove(0);
    (config, shown)
}

fn served(by: Publisher, proof: Proof) -> Wire {
    Wire::Served(Served {
        by,
        document: r#"{"a":1}"#.to_owned(),
        proof,
    })
}

#[test]
fn a_head_names_the_route_its_destination_and_what_it_rendered() {
    let (_, mut shown) = release("slack");
    assert_eq!(head(&shown), "release to slack, sample release (plain)");
    shown.against = Some(Against::Report("daily".to_owned()));
    assert_eq!(head(&shown), "release to slack, report daily (sample view)");
    shown.against = Some(Against::Group(3));
    assert_eq!(head(&shown), "release to slack, samples as one group (3)");
    shown.against = None;
    assert_eq!(head(&shown), "release to slack");
}

#[test]
fn text_shows_the_title_thread_and_each_part_or_why_nothing_renders() {
    let (_, mut shown) = release("slack");
    assert_eq!(
        rendered(&shown),
        [
            "release to slack, sample release (plain):",
            "  title: sample-project v1.2.0",
            "  part 1:",
            "    *Added*",
            "    ",
            "    • a sample change",
        ]
    );
    if let Ok(announcement) = &mut shown.rendered {
        announcement.thread = Some("a thread".to_owned());
    }
    assert_eq!(rendered(&shown)[2], "  thread: a thread");
    shown.rendered = Err("a reason".to_owned());
    assert_eq!(
        rendered(&shown),
        [
            "release to slack, sample release (plain): the templates cannot render this event: a reason"
        ]
    );
    assert_eq!(rendered(&shown), [unrendered(&shown, "a reason")]);
    shown.envelopes = true;
    assert_eq!(
        rendered(&shown),
        [
            "release to slack, sample release (plain): it publishes each event as an envelope rather than a message; --format wire shows it"
        ]
    );
}

#[test]
fn the_wire_names_each_step_its_requests_a_served_document_or_why_it_sends_none() {
    let (config, mut shown) = release("slack");
    shown.against = None;
    let (wire, announcement) = pollster::block_on(wire_of(&config, &shown)).unwrap();
    assert!(announcement.is_some());
    let lines = printed_wire(&shown, &wire);
    same!(
        lines[..3],
        [
            "release to slack:",
            "  post:",
            "    POST [REDACTED:HERALD_SLACK_WEBHOOK]"
        ]
    );
    let Wire::Sent(steps) = wire else {
        panic!("a post sends its requests")
    };
    same!(
        printed_wire(
            &shown,
            &Wire::Sent(vec![stepped(steps[0].step.clone(), Vec::new())])
        ),
        ["release to slack:", "  post: no request"]
    );
    let talked = Conversation {
        to: "smtp.example.org:587".to_owned(),
        opening: Opening::StartTls,
        lines: vec![
            "EHLO example.org".to_owned(),
            "AUTH PLAIN [REDACTED:SMTP_PASSWORD]".to_owned(),
        ],
    };
    same!(
        printed_wire(
            &shown,
            &Wire::Sent(vec![stepped(Step::Post, vec![talked.clone()])])
        ),
        [
            "release to slack:",
            "  post:",
            "    connect to smtp.example.org:587 to be upgraded to TLS:",
            "      EHLO example.org",
            "      AUTH PLAIN [REDACTED:SMTP_PASSWORD]"
        ]
    );
    for (opening, shown) in [
        (Opening::Tls, "connect to smtp.example.org:587 with TLS:"),
        (Opening::Plain, "connect to smtp.example.org:587 plain:"),
    ] {
        let other = Conversation {
            opening,
            ..talked.clone()
        };
        same!(super::connected(&other), shown);
    }
    let held = super::text_json(None, &Wire::Sent(vec![stepped(Step::Post, vec![talked])]));
    same!(
        held["steps"][0]["sessions"],
        json!([{
            "to": "smtp.example.org:587",
            "opened": "connect to smtp.example.org:587 to be upgraded to TLS:",
            "lines": ["EHLO example.org", "AUTH PLAIN [REDACTED:SMTP_PASSWORD]"]
        }])
    );
    same!(
        printed_wire(&shown, &Wire::Unsent("a reason")),
        ["release to slack: a reason"]
    );
    let document = ["    {", "      \"a\": 1", "    }"];
    for (by, proof, said) in [
        (
            Publisher::Actor("herald".to_owned()),
            Proof::Key("KEY".to_owned()),
            "  served, not sent: the actor herald publishes this document in its outbox and delivers it to each follower's inbox in a request signed by [REDACTED:KEY]:",
        ),
        (
            Publisher::Feed,
            Proof::Key("KEY".to_owned()),
            "  served, not sent: herald's feed lists this envelope, proved by [REDACTED:KEY]:",
        ),
        (
            Publisher::Peer("north".to_owned()),
            Proof::Key("KEY".to_owned()),
            "  served, not sent: herald pushes this envelope to the peer north's inbox, proved by [REDACTED:KEY]:",
        ),
    ] {
        let lines = printed_wire(&shown, &served(by, proof));
        same!(lines[..2], ["release to slack:", said]);
        same!(lines[2..], document);
    }
}

#[test]
fn wire_lines_print_the_requests_or_why_none_is_shown() {
    let (config, mut shown) = release("slack");
    let (lines, headers) = pollster::block_on(super::wire_lines(&config, &shown));
    same!(
        lines[..2],
        ["release to slack, sample release (plain):", "  post:"]
    );
    for header in &headers {
        assert!(
            lines
                .iter()
                .any(|line| line.ends_with(&format!(": {header}"))),
            "{header} in {lines:?}"
        );
    }
    assert_ne!(headers, Vec::<String>::new());
    shown.rendered = Err("a reason".to_owned());
    same!(
        pollster::block_on(super::wire_lines(&config, &shown)),
        (
            vec![
                "release to slack, sample release (plain): the templates cannot render this event: a reason"
                    .to_owned()
            ],
            Vec::<String>::new()
        )
    );
}

#[test]
fn a_route_shows_no_wire_without_an_event_or_a_rendered_message_and_envelopes_without_one() {
    let (config, mut shown) = release("slack");
    shown.rendered = Err("a reason".to_owned());
    same!(
        pollster::block_on(wire_of(&config, &shown)).err(),
        Some("a reason")
    );
    shown.envelopes = true;
    assert!(
        pollster::block_on(wire_of(&config, &shown))
            .unwrap()
            .1
            .is_none()
    );
    shown.event = None;
    same!(
        pollster::block_on(wire_of(&config, &shown)).err(),
        Some("it renders no event")
    );
}

#[test]
fn json_holds_what_a_route_renders_against_its_text_and_its_requests_or_its_error() {
    let (config, mut shown) = release("slack");
    let (json, headers) = pollster::block_on(as_json(&config, &shown));
    let request = &json["steps"][0]["requests"][0]["headers"];
    for header in &headers {
        assert!(
            request
                .as_array()
                .is_some_and(|all| all.iter().any(|pair| pair[1] == header.as_str())),
            "{header} in {request}"
        );
    }
    assert_ne!(headers, Vec::<String>::new());
    same!(
        (
            &json["route"],
            &json["destination"],
            &json["against"],
            &json["title"],
            &json["thread"],
            &json["parts"],
            &json["steps"][0]["step"],
            &json["steps"][0]["requests"][0]["method"],
            &json["unsent"],
            &json["served"],
        ),
        (
            &json!("release"),
            &json!("slack"),
            &json!({ "kind": "release", "sample": "plain" }),
            &json!("sample-project v1.2.0"),
            &json!(null),
            &json!(["*Added*\n\n• a sample change"]),
            &json!("post"),
            &json!("POST"),
            &json!(null),
            &json!(null),
        )
    );
    for (against, said) in [
        (
            Some(Against::Report("daily".to_owned())),
            json!({ "report": "daily" }),
        ),
        (Some(Against::Group(2)), json!({ "group": 2 })),
        (None, json!(null)),
    ] {
        shown.against = against;
        same!(
            pollster::block_on(as_json(&config, &shown)).0["against"],
            said
        );
    }
    shown.rendered = Err("a reason".to_owned());
    let (failed, none) = pollster::block_on(as_json(&config, &shown));
    same!(
        (&failed["error"], &failed["steps"]),
        (&json!("a reason"), &json!(null))
    );
    assert_eq!(none, Vec::<String>::new());
}

#[test]
fn json_holds_a_served_document_by_its_publisher_or_why_nothing_is_sent() {
    for (by, said) in [
        (
            Publisher::Actor("herald".to_owned()),
            json!({ "by": "actor", "name": "herald", "proof": "[REDACTED:KEY]", "document": { "a": 1 } }),
        ),
        (
            Publisher::Feed,
            json!({ "by": "feed", "name": null, "proof": "[REDACTED:KEY]", "document": { "a": 1 } }),
        ),
        (
            Publisher::Peer("north".to_owned()),
            json!({ "by": "peer", "name": "north", "proof": "[REDACTED:KEY]", "document": { "a": 1 } }),
        ),
    ] {
        let fields = super::text_json(None, &served(by, Proof::Key("KEY".to_owned())));
        same!(
            (
                &fields["served"],
                &fields["title"],
                &fields["parts"],
                &fields["steps"]
            ),
            (&said, &json!(null), &json!(null), &json!([]))
        );
    }
    let unsent = super::text_json(None, &Wire::Unsent("a reason"));
    same!(
        (&unsent["unsent"], &unsent["served"]),
        (&json!("a reason"), &json!(null))
    );
    let step = super::text_json(None, &Wire::Sent(vec![stepped(Step::Post, Vec::new())]));
    same!(
        step["steps"],
        json!([{ "step": "post", "requests": [], "sessions": [] }])
    );
}

fn stepped(step: Step, conversations: Vec<Conversation>) -> Stepped {
    Stepped {
        step,
        requests: Vec::new(),
        conversations,
    }
}

#[test]
fn a_request_as_json_holds_its_body_as_json_as_text_or_by_its_length_where_sealed() {
    let request = |body: &str| {
        Request::new(Method::Post, SecretText::plain("https://example.org")).body(body)
    };
    assert_eq!(
        request_json(&request(r#"{"a":1}"#))["body"],
        json!({ "a": 1 })
    );
    assert_eq!(
        request_json(&request("To: someone\r\n"))["body"],
        json!("To: someone\r\n")
    );
    let sealed = Request::new(Method::Post, SecretText::plain("https://example.org"))
        .header("Accept", SecretText::plain("text/plain"))
        .sealed_body("a secret");
    assert_eq!(
        request_json(&sealed),
        json!({
            "method": "POST",
            "url": "https://example.org",
            "headers": [["Accept", "text/plain"]],
            "body": "«sealed: 8 bytes»",
        })
    );
    assert_eq!(
        request_json(&Request::new(
            Method::Get,
            SecretText::plain("https://example.org")
        ))["body"],
        json!(null)
    );
}
