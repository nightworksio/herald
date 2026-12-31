use super::*;
use crate::Phrase;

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
            source: None,
            rule: None,
            job: None,
        },
        expires: "2026-12-06T12:00:00Z".parse().unwrap(),
        confirm: Confirm::SignIn,
        snoozes: None,
        signing: BTreeMap::new(),
        handing: BTreeMap::new(),
        pressed: None,
        route: None,
    }
}

fn pressed() -> Pressed {
    Pressed {
        destination: DestinationName::new("team-slack"),
        workspace: Some("T0123456789".to_owned()),
        place: Place::new("C0123456789"),
        message: "1793000000.000100".to_owned(),
        user: "U0123456789".to_owned(),
        button: OfferButton {
            verb: Verb::Review,
            id: id(),
            stage: Stage::Pressed,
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
fn a_button_s_id_names_its_verb_offer_and_stage_and_nothing_else_reads_as_one() {
    let offered = Offered {
        verb: Verb::Review,
        id: id(),
        snoozes: None,
    };
    let button = offered.button();
    assert_eq!(button, format!("herald:review:{}", id()));
    assert_eq!(
        OfferButton::pressed(&button),
        Some(offered.pressing(Stage::Pressed))
    );
    for (stage, suffix) in [(Stage::Confirmed, ":confirm"), (Stage::Done, ":done")] {
        let answered = offered.pressing(stage).id();
        assert_eq!(answered, format!("herald:review:{}{suffix}", id()));
        assert_eq!(
            OfferButton::pressed(&answered),
            Some(offered.pressing(stage))
        );
    }
    for other in [
        format!("herald:subscribe:{}", id()),
        format!("herald:review:{}x", id()),
        format!("herald:review{}", id()),
        format!("herald:review:{}:again", id()),
        format!("herald:review:{}:done:done", id()),
        format!("review:{}", id()),
        "herald:subscribe:widget".to_owned(),
    ] {
        assert_eq!(OfferButton::pressed(&other), None, "{other}");
    }
    for verb in Verb::ALL {
        assert_eq!(Verb::named(verb.name()), Some(verb));
        assert_eq!(
            serde_json::from_str::<Verb>(&format!("\"{}\"", verb.name())).unwrap(),
            verb
        );
    }
    assert_eq!(Verb::named("Review"), None);
    assert_eq!(
        Verb::ALL.map(Verb::name),
        ["rerun", "queue", "dequeue", "snooze", "review"]
    );
    assert_eq!(
        Verb::ALL.map(Verb::signs_in),
        [true, true, true, true, false]
    );
    assert_eq!(
        Verb::ALL.map(Verb::label),
        [
            Phrase::RerunButton,
            Phrase::QueueButton,
            Phrase::DequeueButton,
            Phrase::SnoozeButton,
            Phrase::ReviewButton
        ]
    );
    assert_eq!(
        Verb::ALL.map(Verb::will),
        [
            Phrase::RerunWill,
            Phrase::QueueWill,
            Phrase::DequeueWill,
            Phrase::SnoozeWill,
            Phrase::ApproveWill
        ]
    );
    assert_eq!(
        Verb::ALL.map(Verb::did),
        [
            Phrase::Reran,
            Phrase::Queued,
            Phrase::Dequeued,
            Phrase::Snoozed,
            Phrase::Approved
        ]
    );
}

#[test]
fn an_act_names_the_buttons_of_its_kind() {
    assert_eq!(
        Act::ALL.map(Act::name),
        ["rerun", "snooze", "queue", "review"]
    );
    assert_eq!(Act::Rerun.verbs(), [Verb::Rerun]);
    assert_eq!(Act::Snooze.verbs(), [Verb::Snooze]);
    assert_eq!(Act::Queue.verbs(), [Verb::Queue, Verb::Dequeue]);
    assert_eq!(Act::Review.verbs(), [Verb::Review]);
    for act in Act::ALL {
        assert_eq!(
            serde_json::from_str::<Act>(&format!("\"{}\"", act.name())).unwrap(),
            act
        );
    }
    assert_eq!(Confirm::default(), Confirm::SignIn);
    for (confirm, written) in [
        (Confirm::SignIn, "sign-in"),
        (Confirm::Answer, "answer"),
        (Confirm::None, "none"),
    ] {
        assert_eq!(
            serde_json::to_string(&confirm).unwrap(),
            format!("\"{written}\"")
        );
    }
}

#[test]
fn a_snooze_offers_a_day_and_a_week_where_unset_from_an_hour_to_a_month() {
    assert_eq!(
        SNOOZE,
        [
            SignedDuration::from_hours(24),
            SignedDuration::from_hours(168)
        ]
    );
    assert_eq!(SNOOZE_MOST, 3);
    assert_eq!(SNOOZE_SHORTEST, SignedDuration::from_hours(1));
    assert_eq!(SNOOZE_LONGEST, OFFER_LASTS_MOST);
    for (hours, words) in [
        (1, "an hour"),
        (5, "5 hours"),
        (24, "a day"),
        (48, "2 days"),
        (36, "36 hours"),
        (168, "a week"),
        (336, "2 weeks"),
        (720, "30 days"),
    ] {
        assert_eq!(
            lasting(SignedDuration::from_hours(hours)).to_string(),
            words,
            "{hours}"
        );
    }
    assert_eq!(
        lasting(SignedDuration::from_mins(15)).to_string(),
        "15 minutes"
    );
    assert_eq!(
        lasting(SignedDuration::from_mins(1)).to_string(),
        "a minute"
    );
    assert_eq!(
        lasting(SignedDuration::from_secs(899)).to_string(),
        "14 minutes"
    );
}

#[test]
fn a_short_head_is_its_first_seven_characters() {
    assert_eq!(SHORT_HEAD, 7);
    assert_eq!(short_head("0123456789abcdef"), "0123456");
    assert_eq!(short_head("0123456"), "0123456");
    assert_eq!(short_head("abc"), "abc");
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
    let cases: [(Change, Unbound); 6] = [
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
        (|pressed| pressed.button.verb = Verb::Rerun, Unbound::Post),
    ];
    for (change, unbound) in cases {
        let mut moved = pressed();
        change(&mut moved);
        assert_eq!(offer.reached(&moved, now()), Err(unbound));
    }
    for stage in [Stage::Confirmed, Stage::Done] {
        let mut answered = pressed();
        answered.button.stage = stage;
        answered.message = "1793000000.000900".to_owned();
        assert_eq!(offer.reached(&answered, now()), Ok(()));
        answered.place = Place::new("C9");
        assert_eq!(offer.reached(&answered, now()), Err(Unbound::Post));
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
    let bare = serde_json::to_value(&offer).unwrap();
    for absent in ["snoozes", "signing"] {
        assert!(bare.get(absent).is_none(), "{absent}");
    }
    offer.pressed = Some(now());
    offer.confirm = Confirm::Answer;
    offer.snoozes = Some(SignedDuration::from_hours(24));
    offer.target.source = Some(SourceName::new("acme"));
    offer.target.rule = Some("stale".to_owned());
    offer.target.job = Some(PlannedJob {
        run: "11".to_owned(),
        job: "12".to_owned(),
    });
    offer.signing.insert(
        "U0123456789".to_owned(),
        PendingSignIn {
            sealed: "c2VhbGVk".to_owned(),
            expires: now(),
            interval: 5,
        },
    );
    let written = serde_json::to_string(&offer).unwrap();
    assert_eq!(serde_json::from_str::<Offer>(&written).unwrap(), offer);
    let sealed = PendingSignIn::new(b"sealed", now(), 5);
    assert_eq!(sealed.sealed, "c2VhbGVk");
    assert_eq!(sealed.sealed_bytes(), Some(b"sealed".to_vec()));
    let unsealed = PendingSignIn {
        sealed: "not base64!".to_owned(),
        ..sealed
    };
    assert_eq!(unsealed.sealed_bytes(), None);
    let mut older = bare;
    older.as_object_mut().unwrap().remove("confirm");
    assert_eq!(
        serde_json::from_value::<Offer>(older).unwrap().confirm,
        Confirm::SignIn
    );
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
    let target = Target::of(&pulled_by("github", Kind::PULL_REQUEST, &numbered), None).unwrap();
    assert_eq!(
        target,
        Target {
            host: "forge.example:8443".to_owned(),
            repository: "acme/widget".to_owned(),
            number: 7,
            head: Some("abc123".to_owned()),
            page: "https://forge.example/acme/widget/pull/7/files".to_owned(),
            source: Some(SourceName::new("acme")),
            rule: None,
            job: None,
        }
    );
    assert_eq!(
        Target::of(&pulled_by("forgejo", Kind::PULL_REQUEST, &numbered), None)
            .unwrap()
            .page,
        "https://forge.example/acme/widget/pull/7/files"
    );
    assert_eq!(
        Target::of(&pulled_by("gitlab", Kind::PULL_REQUEST, &numbered), None)
            .unwrap()
            .page,
        "https://forge.example/acme/widget/pull/7"
    );
    assert_eq!(
        Target::of(&pulled_by("npm", Kind::PULL_REQUEST, &numbered), None),
        None
    );
    let issue = Target::of(&pulled_by("github", Kind::ISSUE, &numbered), None).unwrap();
    assert_eq!(issue.head, None);
    let unnumbered = [(NUMBER, Attribute::Text("7".to_owned()))];
    assert_eq!(
        Target::of(&pulled_by("github", Kind::PULL_REQUEST, &unnumbered), None),
        None
    );
    let negative = [(NUMBER, Attribute::Number((-7).into()))];
    assert_eq!(
        Target::of(&pulled_by("github", Kind::PULL_REQUEST, &negative), None),
        None
    );
    let headless = [(NUMBER, Attribute::Number(7.into()))];
    assert_eq!(
        Target::of(&pulled_by("github", Kind::PULL_REQUEST, &headless), None)
            .unwrap()
            .head,
        None
    );
    let unlinked = Event::normalise(crate::event::tests::draft()).unwrap();
    assert_eq!(Target::of(&unlinked, None), None);
}

fn pulled_by(forge: &str, kind: Kind, attributes: &[(&str, Attribute)]) -> Event {
    pulled(forge, kind, attributes).through(&SourceName::new("acme"))
}

fn ruled(kind: Kind, attributes: &[(&str, Attribute)]) -> Event {
    Event::normalise(crate::Draft {
        identity: "rerun/stale/forge.example/acme/widget/pull/7".to_owned(),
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
            "https://forge.example:8443/acme/widget/pull/7".to_owned(),
        )]),
        occurred: now(),
    })
    .unwrap()
}

#[test]
fn a_rule_s_event_is_a_target_through_the_source_reading_its_repository() {
    let text = |text: &str| Attribute::Text(text.to_owned());
    let planned = [
        (NUMBER, Attribute::Number(7.into())),
        (REPOSITORY, text("acme/widget")),
        (RULE, text("stale")),
        (HEAD, text("abc123")),
        (RUN_ID, text("11")),
        (JOB_ID, text("12")),
    ];
    let source = SourceName::new("acme");
    let event = ruled(Kind::RERUN, &planned);
    assert_eq!(Target::of(&event, None), None);
    assert_eq!(
        Target::of(&event, Some((&source, "github"))),
        Some(Target {
            host: "forge.example:8443".to_owned(),
            repository: "acme/widget".to_owned(),
            number: 7,
            head: Some("abc123".to_owned()),
            page: "https://forge.example:8443/acme/widget/pull/7/files".to_owned(),
            source: Some(source.clone()),
            rule: Some("stale".to_owned()),
            job: Some(PlannedJob {
                run: "11".to_owned(),
                job: "12".to_owned(),
            }),
        })
    );
    let runless = ruled(Kind::RERUN, &planned[..5]);
    assert_eq!(
        Target::of(&runless, Some((&source, "github"))).unwrap().job,
        None
    );
    let nudged = ruled(Kind::NUDGE, &planned[..4]);
    let target = Target::of(&nudged, Some((&source, "gitlab"))).unwrap();
    assert_eq!(target.head, None);
    assert_eq!(target.page, "https://forge.example:8443/acme/widget/pull/7");
    let unnamed = ruled(Kind::NUDGE, &planned[..1]);
    assert_eq!(Target::of(&unnamed, Some((&source, "github"))), None);
}

#[test]
fn a_snooze_is_keyed_by_its_rule_and_pull_request_and_reads_back_as_written() {
    let key = SnoozeKey {
        rule: "stale".to_owned(),
        host: "github.com".to_owned(),
        repository: "acme/widget".to_owned(),
        number: 7,
    };
    assert_eq!(key.to_string(), "stale/github.com/acme/widget/pull/7");
    let snoozed = Snoozed {
        key,
        until: now(),
        by: "octocat".to_owned(),
    };
    let written = serde_json::to_string(&snoozed).unwrap();
    assert_eq!(serde_json::from_str::<Snoozed>(&written).unwrap(), snoozed);
}

#[test]
fn a_route_signs_in_where_one_of_its_buttons_does() {
    let acting = |acts: Vec<Act>| crate::Acting {
        acts,
        lasts: OFFER_LASTS,
        confirm: Confirm::SignIn,
        snooze: SNOOZE.to_vec(),
        says_login: false,
        line: crate::ActLine::Thread,
    };
    assert!(!acting(vec![Act::Review]).signs_in());
    assert!(acting(vec![Act::Rerun, Act::Review]).signs_in());
    assert!(!acting(Vec::new()).signs_in());
}

#[test]
fn an_offer_named_by_its_post_is_the_same_for_the_same_post_verb_and_length_alone() {
    let team = DestinationName::new("team");
    let day = Some(SignedDuration::from_hours(24));
    let id = OfferId::of_post((&team, "!r:x", "$p"), Verb::Snooze, day);
    assert_eq!(
        id,
        OfferId::of_post((&team, "!r:x", "$p"), Verb::Snooze, day)
    );
    assert_eq!(OfferId::parse(id.as_str()), Some(id.clone()));
    let others = [
        OfferId::of_post(
            (&DestinationName::new("ops"), "!r:x", "$p"),
            Verb::Snooze,
            day,
        ),
        OfferId::of_post((&team, "!s:x", "$p"), Verb::Snooze, day),
        OfferId::of_post((&team, "!r:x", "$q"), Verb::Snooze, day),
        OfferId::of_post(
            (&team, "!r:x", "$p"),
            Verb::Snooze,
            Some(SignedDuration::from_hours(168)),
        ),
        OfferId::of_post((&team, "!r:x", "$p"), Verb::Queue, None),
        OfferId::of_post((&team, "!r:x", "$p"), Verb::Dequeue, None),
        OfferId::of_post((&team, "!r:x$", "p"), Verb::Snooze, day),
    ];
    for other in &others {
        assert_ne!(other, &id);
    }
}

#[test]
fn a_line_is_named_as_a_config_writes_it() {
    for (line, name) in [
        (ActLine::Thread, "thread"),
        (ActLine::Channel, "channel"),
        (ActLine::Reply, "reply"),
        (ActLine::None, "none"),
    ] {
        assert_eq!(line.name(), name);
        assert_eq!(serde_json::to_value(line).unwrap(), name);
    }
}
