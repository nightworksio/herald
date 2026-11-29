use super::*;

fn id() -> OfferId {
    OfferId::drawn([7; OFFER_BYTES])
}

fn offer() -> Offer {
    Offer {
        id: id(),
        verb: Verb::Review,
        destination: DestinationName::new("team-slack"),
        workspace: "T0123456789".to_owned(),
        channel: "C0123456789".to_owned(),
        message: "1793000000.000100".to_owned(),
        target: Target {
            host: "github.com".to_owned(),
            repository: "acme/widget".to_owned(),
            number: 7,
            head: Some("abc123".to_owned()),
            page: "https://github.com/acme/widget/pull/7/files".to_owned(),
        },
        expires: "2026-12-06T12:00:00Z".parse().unwrap(),
        pressed: None,
    }
}

fn pressed() -> Pressed {
    Pressed {
        destination: DestinationName::new("team-slack"),
        workspace: Some("T0123456789".to_owned()),
        place: Place::new("C0123456789"),
        message: "1793000000.000100".to_owned(),
        user: "U0123456789".to_owned(),
        offered: Offered {
            verb: Verb::Review,
            id: id(),
        },
    }
}

/// A change to a press.
type Change = fn(&mut Pressed);

fn now() -> Timestamp {
    "2026-11-29T12:00:00Z".parse().unwrap()
}

#[test]
fn an_offer_s_id_is_22_base64url_characters_of_16_bytes() {
    let drawn = OfferId::drawn([0xfb; OFFER_BYTES]);
    assert_eq!(drawn.as_str().len(), OFFER_ID);
    assert_eq!(drawn.as_str(), "-_v7-_v7-_v7-_v7-_v7-w");
    assert_eq!(OfferId::parse(drawn.as_str()), Some(drawn.clone()));
    assert_eq!(drawn.to_string(), drawn.as_str());
    for unread in [
        "",
        "-_v7-_v7-_v7-_v7-_v7-",
        "-_v7-_v7-_v7-_v7-_v7-w-",
        "-_v7-_v7-_v7-_v7-_v7+w",
        "-_v7-_v7-_v7-_v7-_v7-x",
        "-_v7-_v7-_v7-_v7-_v7=w",
    ] {
        assert_eq!(OfferId::parse(unread), None, "{unread}");
    }
    let written = serde_json::to_string(&drawn).unwrap();
    assert_eq!(written, format!("\"{drawn}\""));
    assert_eq!(serde_json::from_str::<OfferId>(&written).unwrap(), drawn);
    assert!(serde_json::from_str::<OfferId>("\"short\"").is_err());
}

#[test]
fn a_button_s_id_names_its_verb_and_offer_and_nothing_else_reads_as_one() {
    let offered = Offered {
        verb: Verb::Review,
        id: id(),
    };
    let button = offered.button();
    assert_eq!(button, format!("herald:review:{}", id()));
    assert_eq!(Offered::pressed(&button), Some(offered));
    for other in [
        format!("herald:subscribe:{}", id()),
        format!("herald:review:{}x", id()),
        format!("herald:review{}", id()),
        format!("review:{}", id()),
        "herald:subscribe:widget".to_owned(),
    ] {
        assert_eq!(Offered::pressed(&other), None, "{other}");
    }
    assert_eq!(Verb::named("review"), Some(Verb::Review));
    assert_eq!(Verb::named("Review"), None);
    assert_eq!(
        serde_json::from_str::<Verb>("\"review\"").unwrap(),
        Verb::Review
    );
}

#[test]
fn an_offer_lasts_a_week_where_unset_and_a_month_at_most() {
    assert_eq!(OFFER_LASTS, SignedDuration::from_hours(168));
    assert_eq!(OFFER_LASTS_MOST, SignedDuration::from_hours(720));
}

#[test]
fn a_press_reaches_its_offer_only_on_its_post_in_its_workspace_before_it_ends() {
    let offer = offer();
    assert_eq!(offer.reached(&pressed(), now()), Ok(()));
    let mut threaded = pressed();
    threaded.place = Place {
        id: "1793000000.000200".to_owned(),
        parent: Some("C0123456789".to_owned()),
    };
    assert_eq!(offer.reached(&threaded, now()), Ok(()));
    let cases: [(Change, Unbound); 5] = [
        (
            |pressed| pressed.destination = DestinationName::new("other"),
            Unbound::Destination,
        ),
        (
            |pressed| pressed.workspace = Some("T9".to_owned()),
            Unbound::Workspace,
        ),
        (|pressed| pressed.workspace = None, Unbound::Workspace),
        (|pressed| pressed.place = Place::new("C9"), Unbound::Post),
        (
            |pressed| pressed.message = "1793000000.000101".to_owned(),
            Unbound::Post,
        ),
    ];
    for (change, unbound) in cases {
        let mut moved = pressed();
        change(&mut moved);
        assert_eq!(offer.reached(&moved, now()), Err(unbound));
    }
    assert_eq!(
        offer.reached(&pressed(), offer.expires),
        Err(Unbound::Expired)
    );
    assert_eq!(
        offer.reached(
            &pressed(),
            offer
                .expires
                .checked_sub(SignedDuration::from_secs(1))
                .unwrap()
        ),
        Ok(())
    );
}

#[test]
fn each_reason_a_press_misses_its_offer_reads_as_a_sentence() {
    for (unbound, said) in [
        (
            Unbound::Destination,
            "the button was pressed on another destination than its post's",
        ),
        (
            Unbound::Workspace,
            "the button was pressed in another workspace than its post's",
        ),
        (
            Unbound::Post,
            "the button was pressed on another post than the one it was offered on",
        ),
        (Unbound::Expired, "the offer has ended"),
        (Unbound::Unknown, "herald keeps no offer for this button"),
    ] {
        assert_eq!(unbound.to_string(), said);
    }
}

#[test]
fn an_offer_reads_back_as_written() {
    let mut offer = offer();
    offer.pressed = Some(now());
    let written = serde_json::to_string(&offer).unwrap();
    assert_eq!(serde_json::from_str::<Offer>(&written).unwrap(), offer);
}

fn pulled(forge: &str, kind: Kind, attributes: &[(&str, Attribute)]) -> Event {
    let event = Event::normalise(crate::Draft {
        identity: "github.com/acme/widget/pull/7".to_owned(),
        kind,
        project: "widget".to_owned(),
        attributes: attributes
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
        title: "Widgets".to_owned(),
        body: String::new(),
        links: std::collections::BTreeMap::from([(
            PULL_LINK.to_owned(),
            "https://forge.example/acme/widget/pull/7".to_owned(),
        )]),
        occurred: now(),
    })
    .unwrap();
    event.from_origin(crate::Origin {
        forge: forge.to_owned(),
        host: "forge.example:8443".to_owned(),
        owner: "acme".to_owned(),
        repository: "acme/widget".to_owned(),
        id: "1".to_owned(),
        topics: Vec::new(),
        properties: std::collections::BTreeMap::new(),
        visibility: crate::Visibility::Public,
        areas: None,
        source: None,
    })
}

#[test]
fn a_pull_request_on_a_forge_whose_review_page_herald_knows_is_a_target() {
    let numbered = [
        (NUMBER, Attribute::Number(7.into())),
        (COMMIT, Attribute::Text("abc123".to_owned())),
    ];
    let target = Target::of(&pulled("github", Kind::PULL_REQUEST, &numbered)).unwrap();
    assert_eq!(
        target,
        Target {
            host: "forge.example:8443".to_owned(),
            repository: "acme/widget".to_owned(),
            number: 7,
            head: Some("abc123".to_owned()),
            page: "https://forge.example/acme/widget/pull/7/files".to_owned(),
        }
    );
    assert_eq!(
        Target::of(&pulled("forgejo", Kind::PULL_REQUEST, &numbered))
            .unwrap()
            .page,
        "https://forge.example/acme/widget/pull/7/files"
    );
    assert_eq!(
        Target::of(&pulled("gitlab", Kind::PULL_REQUEST, &numbered))
            .unwrap()
            .page,
        "https://forge.example/acme/widget/pull/7"
    );
    assert_eq!(
        Target::of(&pulled("npm", Kind::PULL_REQUEST, &numbered)),
        None
    );
    let issue = Target::of(&pulled("github", Kind::ISSUE, &numbered)).unwrap();
    assert_eq!(issue.head, None);
    let unnumbered = [(NUMBER, Attribute::Text("7".to_owned()))];
    assert_eq!(
        Target::of(&pulled("github", Kind::PULL_REQUEST, &unnumbered)),
        None
    );
    let negative = [(NUMBER, Attribute::Number((-7).into()))];
    assert_eq!(
        Target::of(&pulled("github", Kind::PULL_REQUEST, &negative)),
        None
    );
    let headless = [(NUMBER, Attribute::Number(7.into()))];
    assert_eq!(
        Target::of(&pulled("github", Kind::PULL_REQUEST, &headless))
            .unwrap()
            .head,
        None
    );
    let unlinked = Event::normalise(crate::event::tests::draft()).unwrap();
    assert_eq!(Target::of(&unlinked), None);
}
