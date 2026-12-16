use lunarlight_http::cookie::MOST_BYTES;

use super::*;

fn viewed(repositories: &[&str]) -> Viewed {
    Viewed {
        source: "gate".to_owned(),
        host: "github.com".to_owned(),
        until: at(NOW),
        repositories: repositories
            .iter()
            .map(|named| (*named).to_owned())
            .collect(),
    }
}

fn pressed(when: &str, host: &str, repository: Option<&str>) -> Happened {
    let mut happened = press(when);
    if let Happening::Press { pull, .. } = &mut happened.did {
        *pull = repository.map(|repository| OnPull {
            host: host.to_owned(),
            repository: repository.to_owned(),
            number: 7,
            head: None,
        });
    }
    happened
}

#[test]
fn a_signed_in_viewer_sees_presses_on_repositories_they_administer_and_nothing_naming_none() {
    let mut day = days().remove(1);
    day.entries.extend([
        pressed("2027-01-15T08:10:00Z", "github.com", Some("o/other")),
        pressed("2027-01-15T08:20:00Z", "ghe.example", Some("o/r")),
        pressed("2027-01-15T08:30:00Z", "github.com", None),
        pressed("2027-01-15T08:40:00Z", "github.com", Some("o/r")),
    ]);
    day.more = 4;
    let forged = forged();
    let page = Page::viewed(&[day.clone()], (at(NOW), 10), (&viewed(&["o/r"]), &forged));
    let shown: Vec<Timestamp> = page.entries.iter().map(|entry| entry.at).collect();
    assert_eq!(
        shown,
        [at("2027-01-15T08:40:00Z"), at("2027-01-15T08:00:00Z")]
    );
    assert_eq!((page.unshown, page.uncounted), (0, 0));
    assert_eq!(page.refused, []);
    let one = Page::viewed(&[day.clone()], (at(NOW), 1), (&viewed(&["o/r"]), &forged));
    assert_eq!((one.entries.len(), one.unshown), (1, 1));
    let none = Page::viewed(&[day], (at(NOW), 10), (&viewed(&[]), &forged));
    assert_eq!(none.entries, []);
}

fn forged() -> BTreeSet<String> {
    BTreeSet::from(["forge".to_owned()])
}

fn of(when: &str, source: &str, origin: Option<(&str, &str)>) -> Happened {
    let mut happened = event(when, "github:o/r#2", Vec::new(), None);
    if let Happening::Event {
        source: named,
        origin: of,
        ..
    } = &mut happened.did
    {
        source.clone_into(named);
        *of = origin.map(|(host, repository)| OfRepository {
            host: host.to_owned(),
            repository: repository.to_owned(),
        });
    }
    happened
}

#[test]
fn a_signed_in_viewer_sees_the_events_of_repositories_they_administer_through_a_forge_source() {
    let mut day = ActivityDay::of(at("2027-01-15T09:00:00Z"));
    day.entries = vec![
        of("2027-01-15T08:00:00Z", "forge", Some(("github.com", "o/r"))),
        of("2027-01-15T08:10:00Z", "ci", Some(("github.com", "o/r"))),
        of("2027-01-15T08:20:00Z", "forge", None),
        of(
            "2027-01-15T08:30:00Z",
            "forge",
            Some(("ghe.example", "o/r")),
        ),
        of(
            "2027-01-15T08:40:00Z",
            "forge",
            Some(("github.com", "o/other")),
        ),
    ];
    let page = Page::viewed(
        &[day.clone()],
        (at(NOW), 10),
        (&viewed(&["o/r"]), &forged()),
    );
    let shown: Vec<Timestamp> = page.entries.iter().map(|entry| entry.at).collect();
    assert_eq!(shown, [at("2027-01-15T08:00:00Z")]);
    let unforged = Page::viewed(
        &[day.clone()],
        (at(NOW), 10),
        (&viewed(&["o/r"]), &BTreeSet::new()),
    );
    assert_eq!(unforged.entries, []);
    assert_eq!(
        named(&day.entries[0], &forged()),
        Some(("github.com", "o/r"))
    );
    assert_eq!(named(&day.entries[1], &forged()), None);
    assert_eq!(named(&day.entries[2], &forged()), None);
}

#[test]
fn a_viewer_is_held_signed_and_fresh_only_within_their_life() {
    let viewer = viewed(&["o/r", "o/s"]);
    let held = viewer.held();
    assert_eq!(Viewed::read(&held), Some(viewer.clone()));
    assert_eq!(Viewed::read(b"{\"source\":\"gate\"}"), None);
    let signed = Viewed::signed(&held);
    assert!(signed.starts_with(VIEWED_PURPOSE.as_bytes()));
    assert!(signed.ends_with(&held));
    let hour = SignedDuration::from_hours(1);
    assert!(viewer.fresh(at(NOW) - hour, hour));
    assert!(!viewer.fresh(at(NOW), hour));
    assert!(!viewer.fresh(at(NOW) - hour - SignedDuration::from_secs(1), hour));
    assert!(viewer.administers("github.com", "o/s"));
    assert!(!viewer.administers("ghe.example", "o/s"));
    assert!(!viewer.administers("github.com", "o/t"));
}

#[test]
fn the_cookie_holds_a_viewer_or_a_pending_sign_in_and_nothing_else() {
    let viewed = Held::Viewed {
        held: b"{}".to_vec(),
        signature: vec![0xfb, 0xff],
    };
    assert_eq!(viewed.value(), "v.e30.-_8");
    assert_eq!(Held::parse(&viewed.value()), Some(viewed.clone()));
    let pending = Held::Pending(vec![1, 2]);
    assert_eq!(pending.value(), "p.AQI");
    assert_eq!(Held::parse("p.AQI"), Some(pending.clone()));
    for value in ["", "v.e30", "v.!.AQ", "v.e30.!", "p.!", "x.AQI"] {
        assert_eq!(Held::parse(value), None, "{value}");
    }
    assert_eq!(
        viewed
            .cookie(SignedDuration::from_hours(1), true)
            .as_deref(),
        Some(
            "__Host-herald-status=v.e30.-_8; Max-Age=3600; Path=/; Secure; HttpOnly; SameSite=Strict"
        )
    );
    assert_eq!(
        pending
            .cookie(SignedDuration::from_mins(10), false)
            .as_deref(),
        Some("__Host-herald-status=p.AQI; Max-Age=600; Path=/; Secure; HttpOnly; SameSite=Lax")
    );
    assert_eq!(
        ended().as_deref(),
        Some("__Host-herald-status=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Strict")
    );
    let headers = [
        ("Host", "herald.example"),
        ("Cookie", "theme=dark; herald-status=no"),
        ("cookie", "a=b;  __Host-herald-status=p.AQI ; c=d"),
    ];
    assert_eq!(
        carried(&headers)
            .map(|value| value.expose().clone())
            .as_deref(),
        Some("p.AQI")
    );
    assert_eq!(carried(&headers[..2]), None);
}

#[test]
fn a_pending_sign_in_is_sealed_whole_and_debugged_without_its_codes() {
    let device = Pending::Device {
        device_code: "device-code-held".to_owned(),
        user_code: "WDJB-MJHT".to_owned(),
        verification: "https://github.com/login/device".to_owned(),
        token: "form-token".to_owned(),
        until: at(NOW),
    };
    let redirect = Pending::Redirect {
        state: "state-held".to_owned(),
        verifier: "verifier-held".to_owned(),
        until: at("2027-01-15T12:10:00Z"),
    };
    for pending in [&device, &redirect] {
        assert_eq!(Pending::read(&pending.plain()).as_ref(), Some(pending));
        let debugged = format!("{pending:?}");
        for held in [
            "device-code-held",
            "form-token",
            "state-held",
            "verifier-held",
        ] {
            assert!(!debugged.contains(held), "{debugged}");
        }
    }
    assert_eq!(device.until(), at(NOW));
    assert_eq!(redirect.until(), at("2027-01-15T12:10:00Z"));
    assert!(format!("{redirect:?}").contains("redirect"));
    assert!(format!("{device:?}").contains("device"));
    assert_eq!(Pending::read(b"{\"flow\":\"other\"}"), None);
}

#[test]
fn the_sign_in_pages_post_and_link_under_the_base_and_escape_every_value() {
    let linked = Linked { base: "/b\"" };
    let both = linked.sign_in((true, true));
    assert!(
        both.contains("<form method=\"post\" action=\"/b&quot;/status/device\">"),
        "{both}"
    );
    assert!(
        both.contains("<a href=\"/b&quot;/status/redirect\">"),
        "{both}"
    );
    assert!(both.contains("href=\"/b&quot;/status.css\""), "{both}");
    assert!(
        !both.contains("<script") && !both.contains("http-equiv"),
        "{both}"
    );
    let device = Linked { base: "" }.sign_in((true, false));
    assert!(
        device.contains("/status/device") && !device.contains("redirect"),
        "{device}"
    );
    let redirect = Linked { base: "" }.sign_in((false, true));
    assert!(
        !redirect.contains("<form") && redirect.contains("/status/redirect"),
        "{redirect}"
    );
    let shown = Linked { base: "" }.device(
        ("<CODE>", "https://github.com/login/device"),
        "tok\"en",
        false,
    );
    assert!(shown.contains("<code>&lt;CODE&gt;</code>"), "{shown}");
    assert!(shown.contains("action=\"/status/device/done\""), "{shown}");
    assert!(
        shown.contains("name=\"token\" value=\"tok&quot;en\""),
        "{shown}"
    );
    assert!(!shown.contains("not seen"), "{shown}");
    let waiting = Linked { base: "" }.device(("C", "https://github.com/login/device"), "t", true);
    assert!(
        waiting.contains("The forge has not seen the code entered yet."),
        "{waiting}"
    );
    let signed = Linked { base: "/b" }.signed_in();
    assert!(
        signed.contains("<meta http-equiv=\"refresh\" content=\"0;url=/b/status\">"),
        "{signed}"
    );
    assert!(signed.contains("<a href=\"/b/status\">"), "{signed}");
    assert_eq!(
        (DEVICE, DONE, REDIRECT, SIGNED_IN, COOKIE),
        (
            "/status/device",
            "/status/device/done",
            "/status/redirect",
            "/status/signed-in",
            "__Host-herald-status"
        )
    );
}

#[test]
fn a_page_read_by_sign_in_lets_a_form_post_to_herald_alone() {
    let policy = |headers: &[(&str, &str)]| {
        headers
            .iter()
            .find(|(named, _)| *named == "content-security-policy")
            .map(|(_, value)| (*value).to_owned())
            .unwrap_or_default()
    };
    assert!(policy(&HEADERS).ends_with("form-action 'none'"));
    assert!(policy(&SIGN_IN_HEADERS).ends_with("form-action 'self'"));
    assert_eq!(
        policy(&HEADERS).replace("'none'", ""),
        policy(&SIGN_IN_HEADERS)
            .replace("'none'", "")
            .replace("form-action 'self'", "form-action ")
    );
    assert_eq!(HEADERS[1..], SIGN_IN_HEADERS[1..]);
    assert_eq!(crate::headers(HEADERS[0].1), HEADERS);
    assert_eq!(crate::headers(SIGN_IN_HEADERS[0].1), SIGN_IN_HEADERS);
}

#[test]
fn a_cookie_fits_where_its_set_cookie_value_holds_at_most_4096_bytes() {
    let lasts = SignedDuration::from_hours(1);
    let sized = |length: usize| {
        (0..4096)
            .flat_map(|held| {
                [32, 33].map(|signed| Held::Viewed {
                    held: vec![b'r'; held],
                    signature: vec![1; signed],
                })
            })
            .find(|viewed| viewed.cookie(lasts, true).unwrap().len() == length)
            .unwrap()
    };
    let at_most = sized(MOST_BYTES);
    assert_eq!(at_most.fitted(lasts, true), at_most.cookie(lasts, true));
    assert_eq!(sized(MOST_BYTES + 1).fitted(lasts, true), None);
}
