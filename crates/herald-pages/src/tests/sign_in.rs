use super::*;

fn viewed(repositories: &[&str]) -> Viewed {
    Viewed {
        host: "github.com".to_owned(),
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
fn a_viewer_is_held_as_their_host_and_each_repository_they_administer() {
    let viewer = viewed(&["o/s", "o/r"]);
    assert_eq!(viewer.held(), "github.com\no/r\no/s");
    assert_eq!(Viewed::read(&viewer.held()), Some(viewer.clone()));
    let none = viewed(&[]);
    assert_eq!(Viewed::read(&none.held()), Some(none));
    assert_eq!(Viewed::read(""), None);
    assert_eq!(Viewed::read("\no/r"), None);
    let split = viewed(&["o/r\no/private", "o/s"]);
    assert_eq!(Viewed::read(&split.held()), Some(viewed(&["o/s"])));
    assert!(viewer.administers("github.com", "o/s"));
    assert!(!viewer.administers("ghe.example", "o/s"));
    assert!(!viewer.administers("github.com", "o/t"));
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
    let at = "https://github.com/login/device?a=\"b";
    let shown = Linked { base: "" }.device(("<CODE>", at), false);
    assert!(shown.contains("<code>&lt;CODE&gt;</code>"), "{shown}");
    assert!(shown.contains("action=\"/status/device/done\""), "{shown}");
    for field in [
        "name=\"code\" value=\"&lt;CODE&gt;\"",
        "name=\"at\" value=\"https://github.com/login/device?a=&quot;b\"",
    ] {
        assert!(shown.contains(field), "{field}: {shown}");
    }
    assert!(!shown.contains("not seen"), "{shown}");
    let waiting = Linked { base: "" }.device(("C", at), true);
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
        (DEVICE, DONE, REDIRECT, SIGNED_IN),
        (
            "/status/device",
            "/status/device/done",
            "/status/redirect",
            "/status/signed-in"
        )
    );
    assert_eq!(
        (COOKIE, SIGN_IN_COOKIE, DEVICE_COOKIE),
        (
            "__Host-herald-status",
            "__Host-herald-status-sign-in",
            "__Host-herald-status-device"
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
