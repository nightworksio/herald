use std::collections::BTreeSet;
use std::net::IpAddr;

use herald_core::{
    Halted, OfRepository, OnPull, PressAnswer, Routing, RunKind, Unadmitted, Verb, Visibility,
};
use jiff::SignedDuration;
use serde_json::Value;

use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn event(
    when: &str,
    identity: &str,
    routes: Vec<Routed>,
    visibility: Option<Visibility>,
) -> Happened {
    Happened {
        at: at(when),
        run: RunKind::Server,
        did: Happening::Event {
            source: "forge".to_owned(),
            identity: identity.to_owned(),
            kind: "pull_request".to_owned(),
            project: "o/r".to_owned(),
            visibility,
            origin: None,
            routes,
        },
    }
}

fn routed(route: &str, outcome: Routing, steps: u32) -> Routed {
    Routed {
        route: route.to_owned(),
        outcome,
        steps,
    }
}

fn press(when: &str) -> Happened {
    Happened {
        at: at(when),
        run: RunKind::Server,
        did: Happening::Press {
            destination: "team".to_owned(),
            workspace: Some("T0123456789".to_owned()),
            chat: "U0ADA00000".to_owned(),
            verb: Verb::Rerun,
            login: Some("ada-login".to_owned()),
            signed_in: Some("ada-signed".to_owned()),
            job: Some("420".to_owned()),
            pull: Some(OnPull {
                host: "github.com".to_owned(),
                repository: "o/r".to_owned(),
                number: 7,
                head: Some("h1".to_owned()),
            }),
            answer: PressAnswer::Done,
        },
    }
}

fn days() -> Vec<ActivityDay> {
    let mut first = ActivityDay::of(at("2027-01-14T09:00:00Z"));
    first.entries = vec![event(
        "2027-01-14T09:00:00Z",
        "github:o/r#1",
        vec![routed("chat", Routing::Sent, 2)],
        Some(Visibility::Public),
    )];
    first.more = 3;
    first.refusing(
        ("gate", Unadmitted::Unverified),
        2,
        at("2027-01-14T09:30:00Z"),
    );
    let mut second = ActivityDay::of(at("2027-01-15T09:00:00Z"));
    second.entries = vec![
        press("2027-01-15T08:00:00Z"),
        event(
            "2027-01-15T10:00:00Z",
            "github:o/r#<script>",
            Vec::new(),
            None,
        ),
    ];
    second.refusing(
        ("gate", Unadmitted::Unverified),
        1,
        at("2027-01-15T11:00:00Z"),
    );
    vec![first, second]
}

const NOW: &str = "2027-01-15T12:00:00Z";

#[test]
fn a_page_shows_the_newest_entries_first_and_counts_the_rest_and_the_refusals() {
    let page = Page::of(&days(), at(NOW), 2);
    assert_eq!((page.version, page.at), (VERSION, at(NOW)));
    let shown: Vec<Timestamp> = page.entries.iter().map(|entry| entry.at).collect();
    assert_eq!(
        shown,
        [at("2027-01-15T10:00:00Z"), at("2027-01-15T08:00:00Z")]
    );
    assert_eq!((page.unshown, page.uncounted), (1, 3));
    assert_eq!(
        page.refused,
        [Refused {
            to: "gate".to_owned(),
            why: "unverified",
            count: 3,
            last: at("2027-01-15T11:00:00Z"),
        }]
    );
    let every = Page::of(&days(), at(NOW), 10);
    assert_eq!((every.entries.len(), every.unshown), (3, 0));
    let Did::Event(event) = &every.entries[2].did else {
        panic!("{:?}", every.entries[2]);
    };
    assert!(!event.private);
    assert_eq!(
        event.routes,
        [Route {
            route: "chat".to_owned(),
            outcome: "sent",
            said: "sent (2 landed)".to_owned(),
            steps: 2,
        }]
    );
}

fn keys(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default()
}

#[test]
fn its_json_is_versioned_and_a_closed_list_of_fields_naming_no_presser() {
    let json: Value = serde_json::from_str(&Page::of(&days(), at(NOW), 10).json()).unwrap();
    let set = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    assert_eq!(
        keys(&json),
        set(&[
            "version",
            "at",
            "entries",
            "unshown",
            "uncounted",
            "refused"
        ])
    );
    assert_eq!(json["version"], 1);
    let entries = json["entries"].as_array().unwrap();
    assert_eq!(keys(&entries[0]), set(&["at", "run", "event"]));
    assert_eq!(
        keys(&entries[0]["event"]),
        set(&["source", "kind", "identity", "project", "private", "routes"])
    );
    assert_eq!(keys(&entries[1]), set(&["at", "run", "press"]));
    assert_eq!(
        keys(&entries[1]["press"]),
        set(&["destination", "verb", "pull", "answer"])
    );
    assert_eq!(
        keys(&entries[1]["press"]["pull"]),
        set(&["host", "repository", "number"])
    );
    assert_eq!(
        keys(&entries[2]["event"]["routes"][0]),
        set(&["route", "outcome", "said", "steps"])
    );
    assert_eq!(
        keys(&json["refused"][0]),
        set(&["to", "why", "count", "last"])
    );
    let text = json.to_string();
    for kept in [
        "U0ADA00000",
        "T0123456789",
        "ada-login",
        "ada-signed",
        "420",
        "h1",
    ] {
        assert!(!text.contains(kept), "{kept} in {text}");
    }
}

#[test]
fn its_html_escapes_every_value_runs_no_script_and_names_no_presser() {
    let html = Page::of(&days(), at(NOW), 10).html("status.css?x=\"y\"");
    assert!(html.starts_with("<!doctype html>"), "{html}");
    assert!(!html.contains("<script"), "{html}");
    assert!(
        html.contains("github:o/r#&lt;script&gt; of o/r (private)"),
        "{html}"
    );
    assert!(html.contains("<link rel=\"stylesheet\" href=\"status.css?x=&quot;y&quot;\">"));
    assert!(html.contains("<td>unrouted</td>"), "{html}");
    assert!(html.contains("<td>chat: sent (2 landed)</td>"), "{html}");
    assert!(html.contains("<td>rerun pressed on team of github.com/o/r#7</td><td>done</td>"));
    assert!(html.contains("<p>3 more entries were counted on busy days but not kept.</p>"));
    assert!(html.contains("<li>3 requests to gate refused: unverified, the last at <time>2027-01-15T11:00:00Z</time></li>"));
    assert!(!html.contains("older entries"), "{html}");
    for kept in ["U0ADA00000", "T0123456789", "ada-login", "ada-signed"] {
        assert!(!html.contains(kept), "{kept} in {html}");
    }
    let some = Page::of(&days(), at(NOW), 1).html("s.css");
    assert!(
        some.contains("<p>2 older entries are kept and not shown.</p>"),
        "{some}"
    );
    let mut unpulled = press("2027-01-15T08:00:00Z");
    if let Happening::Press { pull, .. } = &mut unpulled.did {
        *pull = None;
    }
    let mut day = ActivityDay::of(at(NOW));
    day.entries = vec![unpulled];
    let bare = Page::of(&[day], at(NOW), 10).html("s.css");
    assert!(bare.contains("<td>rerun pressed on team</td>"), "{bare}");
    assert!(!bare.contains("Refused requests"), "{bare}");
    assert!(!bare.contains("busy days"), "{bare}");
}

#[test]
fn an_empty_record_says_so() {
    let page = Page::of(&[], at(NOW), 10);
    assert_eq!(
        (page.entries.len(), page.unshown, page.uncounted),
        (0, 0, 0)
    );
    let html = page.html("s.css");
    assert!(
        html.contains("<p>The activity record holds nothing.</p>"),
        "{html}"
    );
    assert!(!html.contains("<table>"), "{html}");
}

#[test]
fn a_stopped_route_is_said_with_its_reason() {
    let mut day = ActivityDay::of(at(NOW));
    day.entries = vec![event(
        NOW,
        "github:o/r#2",
        vec![routed(
            "chat",
            Routing::Stopped {
                reason: Halted::Store,
            },
            0,
        )],
        Some(Visibility::Private),
    )];
    let html = Page::of(&[day], at(NOW), 10).html("s.css");
    assert!(html.contains("<td>chat: stopped: store</td>"), "{html}");
}

#[test]
fn text_is_escaped_for_html() {
    assert_eq!(
        escaped("a & <b> \"c\" 'd'"),
        "a &amp; &lt;b&gt; &quot;c&quot; &#39;d&#39;"
    );
}

#[test]
fn every_reply_is_uncached_unframed_unreferred_and_reaches_nothing_but_herald() {
    let header = |name: &str| {
        HEADERS
            .iter()
            .find(|(named, _)| *named == name)
            .map(|(_, value)| *value)
    };
    assert!(
        header("content-security-policy").is_some_and(|policy| policy.starts_with(
            "default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'"
        ))
    );
    assert_eq!(header("referrer-policy"), Some("no-referrer"));
    assert_eq!(header("cache-control"), Some("no-store"));
    assert_eq!(header("x-content-type-options"), Some("nosniff"));
    assert_eq!(header("x-frame-options"), Some("DENY"));
    assert!(
        !STYLE.contains("url(") && !STYLE.contains("@import"),
        "{STYLE}"
    );
    assert_eq!(
        (PAGE, JSON, STYLESHEET),
        (
            "/herald/status",
            "/herald/status.json",
            "/herald/status.css"
        )
    );
    assert_eq!(STYLESHEET, format!("/herald/{LINKED}"));
    assert!(PAGE.starts_with("/herald/") && !PAGE["/herald/".len()..].contains('/'));
}

#[test]
fn a_link_carries_its_end_and_signature_and_is_good_only_within_its_life() {
    let until = at("2027-01-15T12:15:00Z");
    assert_eq!(
        Link::signed(until),
        format!("herald status page until {}", until.as_second()).into_bytes()
    );
    let link = Link {
        until,
        signature: vec![0xfb, 0xff, 1],
    };
    let query = link.query();
    assert_eq!(query, format!("until={}&signature=-_8B", until.as_second()));
    assert_eq!(Link::parse(&query), Some(link.clone()));
    assert_eq!(LINK_LASTS, SignedDuration::from_mins(15));
    let lasts = LINK_LASTS;
    assert!(link.fresh(at(NOW), lasts));
    assert!(!link.fresh(at("2027-01-15T11:59:59Z"), lasts));
    assert!(!link.fresh(until, lasts));
    assert!(link.fresh(at("2027-01-15T12:14:59Z"), lasts));
    for broken in [
        "",
        "until=1",
        "signature=AA",
        "until=x&signature=AA",
        "until=1&signature=*",
        "until=1&until=2&signature=AA",
        "until=1&signature=AA&signature=AQ",
        "until=1&signature=AA&more=1",
        "until=99999999999999999&signature=AA",
    ] {
        assert_eq!(Link::parse(broken), None, "{broken}");
    }
}

#[test]
fn a_viewer_is_taken_only_from_the_proxy_the_config_names() {
    let proxy: IpAddr = "10.0.0.1".parse().unwrap();
    let mapped: IpAddr = "::ffff:10.0.0.1".parse().unwrap();
    let other: IpAddr = "10.0.0.2".parse().unwrap();
    assert_eq!(proxied(Some(proxy), &[proxy], Some(" ada ")), Ok("ada"));
    assert_eq!(proxied(Some(mapped), &[proxy], Some("ada")), Ok("ada"));
    assert_eq!(proxied(Some(proxy), &[mapped], Some("ada")), Ok("ada"));
    assert_eq!(
        proxied(Some(other), &[proxy], Some("ada")),
        Err(Unproxied::Elsewhere)
    );
    assert_eq!(
        proxied(None, &[proxy], Some("ada")),
        Err(Unproxied::Unplaced)
    );
    assert_eq!(
        proxied(Some(proxy), &[proxy], Some("  ")),
        Err(Unproxied::Anonymous)
    );
    assert_eq!(
        proxied(Some(proxy), &[proxy], None),
        Err(Unproxied::Anonymous)
    );
    assert_eq!(
        proxied(Some(proxy), &[], Some("ada")),
        Err(Unproxied::Elsewhere)
    );
    for unproxied in [
        Unproxied::Unplaced,
        Unproxied::Elsewhere,
        Unproxied::Anonymous,
    ] {
        assert!(unproxied.why().starts_with("the "), "{unproxied:?}");
    }
}

mod sign_in;
