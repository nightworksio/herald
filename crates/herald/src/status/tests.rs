use herald_core::{Halted, OnPull, PressAnswer, Routing, RunKind, Unadmitted, Verb, Visibility};

use super::*;

fn at(at: &str) -> Timestamp {
    at.parse().unwrap()
}

fn asked<'a>() -> Asked<'a> {
    Asked {
        since: None,
        route: None,
        source: None,
        outcome: None,
        format: Shown::Text,
        printed: Printed::Withheld,
        summary: false,
    }
}

fn routed(route: &str, outcome: Routing) -> Routed {
    Routed {
        route: route.to_owned(),
        outcome,
        steps: 0,
    }
}

fn event(when: &str, routes: Vec<Routed>, visibility: Option<Visibility>) -> Happened {
    Happened {
        at: at(when),
        run: RunKind::Server,
        did: Happening::Event {
            source: "forge".to_owned(),
            identity: "github.com/1/v1".to_owned(),
            kind: "release".to_owned(),
            project: "a|b".to_owned(),
            visibility,
            origin: None,
            routes,
        },
    }
}

fn press(when: &str) -> Happened {
    Happened {
        at: at(when),
        run: RunKind::Server,
        did: Happening::Press {
            destination: "team".to_owned(),
            workspace: None,
            chat: "U1".to_owned(),
            verb: Verb::Review,
            login: None,
            signed_in: None,
            job: None,
            pull: Some(OnPull {
                host: "github.com".to_owned(),
                repository: "o/r".to_owned(),
                number: 7,
                head: None,
            }),
            answer: PressAnswer::Given,
        },
    }
}

fn refusals(count: u64, last: &str) -> RefusedRequests {
    RefusedRequests {
        to: "sources.forge".to_owned(),
        why: Unadmitted::Unverified,
        count,
        last: at(last),
    }
}

fn days() -> Vec<ActivityDay> {
    vec![
        ActivityDay {
            day: "2027-01-14".to_owned(),
            entries: vec![event(
                "2027-01-14T10:00:00Z",
                vec![routed("chat", Routing::Sent)],
                Some(Visibility::Public),
            )],
            more: 2,
            refused: vec![refusals(2, "2027-01-14T12:00:00Z")],
        },
        ActivityDay {
            day: "2027-01-15".to_owned(),
            entries: vec![
                event(
                    "2027-01-15T08:00:00Z",
                    vec![
                        routed("chat", Routing::Already),
                        routed(
                            "mail",
                            Routing::Stopped {
                                reason: Halted::Unreachable,
                            },
                        ),
                    ],
                    Some(Visibility::Public),
                ),
                event("2027-01-15T09:00:00Z", Vec::new(), None),
                press("2027-01-15T10:00:00Z"),
            ],
            more: 0,
            refused: vec![refusals(3, "2027-01-15T11:00:00Z")],
        },
    ]
}

fn shown(asked: &Asked<'_>, since: Option<&str>) -> Vec<String> {
    Window::of(&days(), asked, since.map(at))
        .entries
        .iter()
        .flat_map(lines)
        .collect()
}

#[test]
fn every_entry_is_shown_newest_first_one_line_for_each_route() {
    assert_eq!(
        shown(&asked(), None),
        [
            "2027-01-15T10:00:00Z server review pressed on team by U1 of github.com/o/r#7: given",
            "2027-01-15T09:00:00Z server forge release github.com/1/v1 of a|b: unrouted",
            "2027-01-15T08:00:00Z server forge release github.com/1/v1 of a|b: chat already",
            "2027-01-15T08:00:00Z server forge release github.com/1/v1 of a|b: mail stopped: unreachable",
            "2027-01-14T10:00:00Z server forge release github.com/1/v1 of a|b: chat sent",
        ]
    );
    assert_eq!(
        shown(&asked(), Some("2027-01-15T09:30:00Z")).len(),
        1,
        "since a time"
    );
    let all = Window::of(&days(), &asked(), None);
    assert_eq!(all.refused, [refusals(5, "2027-01-15T11:00:00Z")]);
    assert_eq!(
        refusal_line(&all.refused[0]),
        "5 requests to sources.forge refused: unverified, the last at 2027-01-15T11:00:00Z"
    );
    let today = Window::of(&days(), &asked(), Some(at("2027-01-15T00:00:00Z")));
    assert_eq!(today.refused, [refusals(3, "2027-01-15T11:00:00Z")]);
    let since = Window::of(&days(), &asked(), Some(at("2027-01-15T00:00:00Z")));
    assert_eq!(since.uncounted, 0, "the busy day before is not reached");
    assert_eq!(Window::of(&days(), &asked(), None).uncounted, 2);
}

#[test]
fn a_route_a_source_or_an_outcome_narrows_what_is_shown() {
    let route = Asked {
        route: Some("mail"),
        ..asked()
    };
    assert_eq!(
        shown(&route, None),
        [
            "2027-01-15T08:00:00Z server forge release github.com/1/v1 of a|b: mail stopped: unreachable"
        ]
    );
    assert!(Window::of(&days(), &route, None).stopped());
    let sent = Asked {
        outcome: Some("sent"),
        ..asked()
    };
    assert_eq!(shown(&sent, None).len(), 1);
    assert!(!Window::of(&days(), &sent, None).stopped());
    let unrouted = Asked {
        outcome: Some(UNROUTED),
        ..asked()
    };
    assert_eq!(shown(&unrouted, None).len(), 1);
    let given = Asked {
        outcome: Some("given"),
        ..asked()
    };
    assert_eq!(shown(&given, None).len(), 1);
    assert_eq!(Window::of(&days(), &given, None).refused, []);
    let unverified = Asked {
        outcome: Some("unverified"),
        ..asked()
    };
    assert_eq!(shown(&unverified, None), Vec::<String>::new());
    assert_eq!(Window::of(&days(), &unverified, None).refused.len(), 1);
    let source = Asked {
        source: Some("forge"),
        ..asked()
    };
    assert_eq!(shown(&source, None).len(), 4, "no press");
    assert_eq!(Window::of(&days(), &source, None).refused, [], "no refusal");
    let other = Asked {
        source: Some("other"),
        ..asked()
    };
    assert_eq!(shown(&other, None), Vec::<String>::new());
}

#[test]
fn private_entries_are_withheld_and_counted_unless_said_private() {
    let window = Window::of(&days(), &asked(), None);
    let listed = window.listed(Printed::Withheld);
    assert_eq!((listed.entries.len(), listed.withheld), (2, 2));
    assert_eq!(
        counted(&listed),
        [
            "2 private entries were withheld; --private, or [cli] private, prints them.",
            "2 more entries were counted on busy days but not kept.",
        ]
    );
    for printed in [Printed::Configured, Printed::Asked] {
        let listed = window.listed(printed);
        assert_eq!((listed.entries.len(), listed.withheld), (4, 0));
    }
    assert_eq!(
        counted(&Listed {
            entries: Vec::new(),
            withheld: 0,
            uncounted: 0,
            refused: &[],
            sources: &Sources::default(),
        }),
        Vec::<String>::new()
    );
}

#[test]
fn a_summary_shows_public_entries_alone_each_shown_literally() {
    let window = Window::of(&days(), &asked(), None);
    let summary = summarised(&window);
    assert!(summary.starts_with("## herald status\n\n| What herald did |\n| --- |\n| 2027"));
    assert!(
        summary.contains("of a&#124;b&#58; chat sent |\n"),
        "{summary}"
    );
    assert!(
        summary.contains("| 5 requests to sources.forge refused&#58; unverified"),
        "{summary}"
    );
    assert!(!summary.contains("pressed"), "{summary}");
    assert!(summary.ends_with("\n2 private entries are not shown here.\n"));
    let quiet = summarised(&Window::default());
    assert_eq!(
        quiet,
        "## herald status\n\nNothing public happened in the window.\n"
    );
}

#[test]
fn a_summary_keeps_within_its_bytes_and_counts_the_rows_left_out() {
    let rows: Vec<String> = ["first", "second", "third"]
        .map(|row| format!("| {} |\n", row.repeat(40)))
        .to_vec();
    let head = "## herald status\n\n| What herald did |\n| --- |\n";
    let withheld = "\n2 private entries are not shown here.\n";
    let whole = fitted(&rows, 2, usize::MAX);
    assert_eq!(whole, [head, &rows.concat(), withheld].concat());
    let most = whole.len() - 1;
    let cut = fitted(&rows, 2, most);
    assert!(cut.len() <= most, "{cut}");
    assert_eq!(
        cut,
        [
            head,
            &rows[..2].concat(),
            &format!(
                "\n1 of 3 entries are left out: a job's summary holds at most {most} bytes.\n"
            ),
            withheld,
        ]
        .concat()
    );
    assert_eq!(
        fitted(&[], 0, usize::MAX),
        "## herald status\n\nNothing public happened in the window.\n"
    );
}

#[test]
fn a_press_naming_no_pull_request_is_one_line_naming_its_answer() {
    let mut unpulled = press("2027-01-15T10:00:00Z");
    if let Happening::Press { pull, answer, .. } = &mut unpulled.did {
        *pull = None;
        *answer = PressAnswer::Unknown;
    }
    assert_eq!(
        lines(&unpulled),
        ["2027-01-15T10:00:00Z server review pressed on team by U1: unknown"]
    );
}
