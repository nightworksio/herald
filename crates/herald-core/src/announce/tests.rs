use std::collections::BTreeMap;

use super::*;
use crate::event::tests::{draft, event};
use crate::event::{Draft, Event};
use crate::marker::Marker;
use crate::profile::fixtures::{DISCORD, MATRIX, PLAIN, SLACK};
use crate::profile::{Features, Limits, MentionStyle, Pins, Threads};
use crate::render::Form;
use crate::route::tests::route_for;
use crate::route::{Rendering, Thread};

const fn profile(title: usize, text: usize) -> Profile {
    Profile {
        markup: PLAIN,
        measure: Measure::Chars,
        limits: Limits {
            title,
            text,
            followup: text,
            thread_name: 12,
        },
        features: Features {
            threads: Threads::FromMessage,
            crosspost: true,
            pins: Pins::Many,
            reads_back: true,
            edits: true,
            mentions: MentionStyle::Roles,
            people: false,
            interactions: true,
        },
        symbols: crate::Symbols::DEFAULT,
    }
}

const WIDE: Profile = profile(256, 4096);

const NARROW: Profile = profile(10, 5);

fn marks() -> Marks {
    Marks {
        route: Marker::of(b"route"),
        announcement: Marker::of(b"mac"),
    }
}

fn links() -> Vec<LinkSpec> {
    vec![LinkSpec::named("release"), LinkSpec::named("changelog")]
}

fn template_of(route: &Route) -> &TemplateName {
    route
        .rendering
        .as_ref()
        .and_then(|rendering| rendering.of(event().kind()))
        .unwrap()
}

fn templates(route: &Route) -> Templates {
    Templates::compile(
        &[
            (
                &title_template(template_of(route)),
                "📦 {{ event.project }} {{ event.attributes.version }}",
                Form::Line,
            ),
            (
                &body_template(template_of(route)),
                "{{ event.body }}",
                Form::Markdown,
            ),
            (
                &thread_template(&route.id),
                "{{ event.project }} {{ event.attributes.version }}",
                Form::Line,
            ),
        ],
        crate::Sandbox::DEFAULT,
    )
    .unwrap()
}

fn threaded() -> Route {
    let mut route = route_for("php-mutation-gate-releases", "php-mutation-gate");
    route.delivery.thread = Some(Thread {
        name: String::new(),
        archive_after: None,
        lock_after: None,
    });
    route
}

#[test]
fn an_event_is_announced_with_its_key_title_parts_thread_and_link() {
    let route = threaded();
    let announcement = announce(
        (&event()).into(),
        &route,
        &templates(&route),
        (&WIDE, &|candidate| WIDE.fits(candidate)),
        "0.1.0",
        marks(),
        &links(),
    )
    .unwrap();
    assert_eq!(announcement.key, Key::derive(&route.id, event().identity()));
    assert_eq!(announcement.marks, marks());
    assert_eq!(announcement.replaces, None);
    assert_eq!(announcement.route, route.id);
    assert_eq!(announcement.title.plain(), "📦 php-mutation-gate v0.1.0");
    assert_eq!(
        announcement
            .parts
            .iter()
            .map(|part| part.body.as_str())
            .collect::<Vec<_>>(),
        ["Added\n\n- the gate"]
    );
    assert_eq!(announcement.thread.as_deref(), Some("php-mutatio…"));
    assert_eq!(
        announcement.link.as_deref(),
        Some("https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0")
    );
    assert_eq!(
        announcement.buttons,
        [Button {
            name: "release".to_owned(),
            label: None,
            url: announcement.link.clone().unwrap(),
        }]
    );
    assert!(!announcement.prerelease);
    assert_eq!(announcement.occurred, event().occurred());
    assert_eq!(announcement.part(0), announcement.parts.first());
    assert_eq!(announcement.part(1), None);
}

#[test]
fn each_list_of_users_past_the_room_is_a_message_after_the_parts() {
    let route = threaded();
    let mut announcement = announce(
        (&event()).into(),
        &route,
        &templates(&route),
        (&WIDE, &|candidate| WIDE.fits(candidate)),
        "0.1.0",
        marks(),
        &links(),
    )
    .unwrap();
    announcement.mentioned_after = vec![vec!["a".to_owned()], vec!["b".to_owned(), "c".to_owned()]];
    assert_eq!(announcement.messages(), 3);
    assert_eq!(announcement.mentioned_in(0), None);
    assert_eq!(announcement.mentioned_in(1), Some(&["a".to_owned()][..]));
    assert_eq!(
        announcement.mentioned_in(2),
        Some(&["b".to_owned(), "c".to_owned()][..])
    );
    assert_eq!(announcement.mentioned_in(3), None);
}

#[test]
fn a_route_without_a_thread_names_none_and_a_long_body_is_cut() {
    let route = route_for("r", "php-mutation-gate");
    let long = Event::normalise(Draft {
        body: "one\n\ntwo\n\nthree".to_owned(),
        attributes: crate::versioned("v0.1.0", true),
        ..draft()
    })
    .unwrap();
    let announcement = announce(
        (&long).into(),
        &route,
        &templates(&route),
        (&NARROW, &|candidate| NARROW.fits(candidate)),
        "0.1.0",
        marks(),
        &links(),
    )
    .unwrap();
    assert_eq!(announcement.thread, None);
    assert_eq!(announcement.title.plain(), "📦 php-mut…");
    assert_eq!(announcement.parts.len(), 3);
    assert!(announcement.prerelease);
}

#[test]
fn without_a_release_link_the_first_link_is_used_and_the_changelog_kept() {
    let route = route_for("r", "php-mutation-gate");
    let other = Event::normalise(Draft {
        links: BTreeMap::from([
            ("download".to_owned(), "https://example.org/d".to_owned()),
            ("changelog".to_owned(), "https://example.org/c".to_owned()),
        ]),
        ..draft()
    })
    .unwrap();
    let announcement = announce(
        (&other).into(),
        &route,
        &templates(&route),
        (&WIDE, &|candidate| WIDE.fits(candidate)),
        "0",
        marks(),
        &links(),
    )
    .unwrap();
    assert_eq!(announcement.link.as_deref(), Some("https://example.org/c"));
    assert_eq!(
        announcement.buttons,
        [Button {
            name: "changelog".to_owned(),
            label: None,
            url: "https://example.org/c".to_owned(),
        }]
    );
    let bare = Event::normalise(Draft {
        links: BTreeMap::new(),
        ..draft()
    })
    .unwrap();
    assert_eq!(
        announce(
            (&bare).into(),
            &route,
            &templates(&route),
            (&WIDE, &|candidate| WIDE.fits(candidate)),
            "0",
            marks(),
            &links(),
        )
        .unwrap()
        .link,
        None
    );
}

#[test]
fn a_part_is_cut_where_its_destination_says_it_no_longer_fits() {
    let route = threaded();
    let seen = std::cell::RefCell::new(Vec::new());
    let fits = |candidate: Candidate<'_>| {
        seen.borrow_mut().push((
            candidate.title.to_owned(),
            candidate.marks.clone(),
            candidate.link.map(ToOwned::to_owned),
            candidate.first,
        ));
        !candidate.text.body.contains("\n\n")
    };
    let announcement = announce(
        (&event()).into(),
        &route,
        &templates(&route),
        (&WIDE, &fits),
        "0.1.0",
        marks(),
        &links(),
    )
    .unwrap();
    assert_eq!(
        announcement
            .parts
            .iter()
            .map(|part| part.body.as_str())
            .collect::<Vec<_>>(),
        ["Added", "- the gate"]
    );
    let seen = seen.into_inner();
    let link = "https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0";
    assert!(seen.iter().all(|(title, marked, linked, _)| {
        title == "📦 php-mutation-gate v0.1.0"
            && *marked == marks()
            && linked.as_deref() == Some(link)
    }));
    assert!(seen.iter().any(|(_, _, _, first)| *first));
    assert!(seen.iter().any(|(_, _, _, first)| !*first));
}

#[test]
fn a_profile_fits_a_first_part_to_its_text_and_a_later_one_to_its_followup() {
    let profile = Profile {
        limits: Limits {
            followup: 3,
            ..WIDE.limits
        },
        ..WIDE
    };
    let marks = marks();
    let text = Text {
        body: "four".to_owned(),
        html: None,
    };
    let candidate = |first| Candidate {
        title: "",
        marks: &marks,
        link: None,
        text: &text,
        first,
    };
    assert!(profile.fits(candidate(true)));
    assert!(!profile.fits(candidate(false)));
}

#[test]
fn an_announcement_is_written_with_its_destination_s_symbols() {
    let route = threaded();
    let profile = Profile {
        symbols: crate::Symbols {
            bullet: Some('*'),
            ..crate::Symbols::DEFAULT
        },
        ..profile(256, 4096)
    };
    let announcement = announce(
        (&event()).into(),
        &route,
        &templates(&route),
        (&profile, &|candidate| profile.fits(candidate)),
        "0.1.0",
        marks(),
        &links(),
    )
    .unwrap();
    assert_eq!(announcement.parts[0].body, "Added\n\n* the gate");
}

#[test]
fn a_template_that_fails_fails_the_announcement() {
    let route = threaded();
    let broken = Templates::compile(&[], crate::Sandbox::DEFAULT).unwrap();
    assert_eq!(
        announce(
            (&event()).into(),
            &route,
            &broken,
            (&WIDE, &|candidate| WIDE.fits(candidate)),
            "0",
            marks(),
            &links()
        )
        .unwrap_err()
        .to_string(),
        "template package-release/title: template not found: template \"package-release/title\" does not exist"
    );
    let untemplated = Route {
        rendering: None,
        ..route.clone()
    };
    assert_eq!(
        announce(
            (&event()).into(),
            &untemplated,
            &broken,
            (&WIDE, &|candidate| WIDE.fits(candidate)),
            "0",
            marks(),
            &links()
        )
        .unwrap_err()
        .to_string(),
        format!(
            "template {}: the route names no template; it publishes each event as an envelope",
            route.id.as_str()
        )
    );
    let unkinded = Route {
        rendering: Some(Rendering::Kinds(BTreeMap::new())),
        ..route.clone()
    };
    assert_eq!(
        announce(
            (&event()).into(),
            &unkinded,
            &broken,
            (&WIDE, &|candidate| WIDE.fits(candidate)),
            "0",
            marks(),
            &links()
        )
        .unwrap_err()
        .to_string(),
        format!(
            "template {}: the route renders by each kind's template and has none for a \"{}\" event",
            route.id.as_str(),
            event().kind()
        )
    );
    let no_body = Templates::compile(
        &[(&title_template(template_of(&route)), "t", Form::Line)],
        crate::Sandbox::DEFAULT,
    )
    .unwrap();
    assert_eq!(
        announce(
            (&event()).into(),
            &route,
            &no_body,
            (&WIDE, &|candidate| WIDE.fits(candidate)),
            "0",
            marks(),
            &links(),
        )
        .unwrap_err()
        .to_string(),
        "template package-release/body: template not found: template \"package-release/body\" does not exist"
    );
    let no_thread = Templates::compile(
        &[
            (&title_template(template_of(&route)), "t", Form::Line),
            (&body_template(template_of(&route)), "b", Form::Markdown),
        ],
        crate::Sandbox::DEFAULT,
    )
    .unwrap();
    assert_eq!(
        announce(
            (&event()).into(),
            &route,
            &no_thread,
            (&WIDE, &|candidate| WIDE.fits(candidate)),
            "0",
            marks(),
            &links(),
        )
        .unwrap_err()
        .to_string(),
        "template route/php-mutation-gate-releases/thread: template not found: template \"route/php-mutation-gate-releases/thread\" does not exist"
    );
}

#[test]
fn text_is_shortened_between_graphemes_with_an_ellipsis() {
    assert_eq!(shortened("short", 5, Measure::Chars), "short");
    assert_eq!(shortened("a long title", 7, Measure::Chars), "a long…");
    assert_eq!(shortened("éééé", 5, Measure::Bytes), "é…");
    assert_eq!(
        shortened("👨\u{200d}👩\u{200d}👧 family", 4, Measure::Chars),
        "…"
    );
    assert_eq!(shortened("long", 0, Measure::Chars), "");
    assert_eq!(shortened("long", 2, Measure::Bytes), "");
}

#[test]
fn template_names_are_namespaced_by_part() {
    assert_eq!(title_template(&TemplateName::new("t")), "t/title");
    assert_eq!(body_template(&TemplateName::new("t")), "t/body");
    assert_eq!(thread_template(&RouteId::new("r")), "route/r/thread");
}

#[test]
fn a_title_is_plain_as_written_and_shown_inert_in_every_dialect() {
    use crate::markup::inert::literal_inert;
    for written in [
        "v2 @alice@mastodon.social #tag",
        "<@123> <!everyone> **bold** [a](https://evil.example) @room",
        "a <b> & c",
    ] {
        let title = Title::new(written);
        assert_eq!(title.plain(), written);
        for markup in [DISCORD, SLACK, MATRIX, PLAIN] {
            let shown = title.shown(markup);
            assert_eq!(
                literal_inert(&shown, markup),
                Ok(()),
                "{written:?} in {markup:?}"
            );
        }
    }
}

#[test]
fn a_button_is_labelled_by_the_config_or_as_herald_words_its_link_or_by_its_name() {
    let button = |name: &str, label: Option<&str>| Button {
        name: name.to_owned(),
        label: label.map(ToOwned::to_owned),
        url: "https://example.org".to_owned(),
    };
    let wording = Wording::default();
    assert_eq!(button("release", None).label(&wording), "Release");
    assert_eq!(button("changelog", None).label(&wording), "Changelog");
    assert_eq!(button("entry", None).label(&wording), "Read");
    assert_eq!(button("status", None).label(&wording), "status");
    assert_eq!(button("release", Some("Notes")).label(&wording), "Notes");
    let dutch = Wording::of(Some(&BTreeMap::from([(
        Phrase::EntryLink,
        "Lezen".to_owned(),
    )])));
    assert_eq!(button("entry", None).label(&dutch), "Lezen");
}

#[test]
fn a_kind_s_links_become_buttons_in_its_order_where_the_event_carries_them() {
    let route = threaded();
    let linked = Event::normalise(Draft {
        links: BTreeMap::from([
            ("changelog".to_owned(), "https://example.org/c".to_owned()),
            ("status".to_owned(), "https://example.org/s".to_owned()),
            ("release".to_owned(), "https://example.org/r".to_owned()),
        ]),
        ..draft()
    })
    .unwrap();
    let order = [
        LinkSpec {
            name: "status".to_owned(),
            label: Some("Status page".to_owned()),
        },
        LinkSpec::named("missing"),
        LinkSpec::named("release"),
    ];
    let announcement = announce(
        (&linked).into(),
        &route,
        &templates(&route),
        (&WIDE, &|candidate| WIDE.fits(candidate)),
        "0",
        marks(),
        &order,
    )
    .unwrap();
    let buttons: Vec<(&str, Option<&str>, &str)> = announcement
        .buttons
        .iter()
        .map(|button| {
            (
                button.name.as_str(),
                button.label.as_deref(),
                button.url.as_str(),
            )
        })
        .collect();
    assert_eq!(
        buttons,
        [
            ("status", Some("Status page"), "https://example.org/s"),
            ("release", None, "https://example.org/r"),
        ]
    );
}

#[test]
fn a_group_is_announced_under_its_key_as_its_lead_renders() {
    let route = threaded();
    let lead = event();
    let other = Event::normalise(Draft {
        identity: "github.com/2/v0.1.0".to_owned(),
        project: "other".to_owned(),
        ..draft()
    })
    .unwrap();
    let members = [&lead, &other];
    let subject = Subject {
        event: &lead,
        group: Some(crate::Group {
            key: "v0.1.0",
            events: &members,
        }),
        view: None,
    };
    assert_eq!(subject.identity(), crate::group_identity("v0.1.0"));
    let grouped = announce(
        subject,
        &route,
        &templates(&route),
        (&WIDE, &|candidate| WIDE.fits(candidate)),
        "0.1.0",
        marks(),
        &links(),
    )
    .unwrap();
    assert_eq!(
        grouped.key,
        Key::derive(&route.id, &crate::group_identity("v0.1.0"))
    );
    assert_eq!(grouped.project, "php-mutation-gate");
    assert_eq!(grouped.title.plain(), "📦 php-mutation-gate v0.1.0");
    assert_eq!(Subject::from(&other).identity(), *other.identity());
    assert_eq!(
        group_template(&route.id),
        "route/php-mutation-gate-releases/group"
    );
}

#[test]
fn a_withdrawal_carries_its_key_marks_and_route_and_renders_nothing() {
    let key = Key::derive(&RouteId::new("r"), &crate::Identity::new("i"));
    let at: Timestamp = "2026-11-17T12:00:00Z".parse().unwrap();
    let withdrawing = Announcement::withdrawing(key, marks(), RouteId::new("r"), at);
    assert_eq!(withdrawing.key, key);
    assert_eq!(withdrawing.marks, marks());
    assert_eq!(withdrawing.route, RouteId::new("r"));
    assert_eq!(withdrawing.occurred, at);
    assert_eq!(withdrawing.title.plain(), "");
    assert_eq!(withdrawing.messages(), 0);
    assert_eq!(withdrawing.link, None);
}
