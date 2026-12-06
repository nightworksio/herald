use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::*;

fn at() -> Timestamp {
    "2026-11-29T10:00:00Z".parse().unwrap()
}

fn event(routes: Vec<Routed>, visibility: Option<Visibility>) -> Happened {
    Happened {
        at: at(),
        run: RunKind::Poll,
        did: Happening::Event {
            source: "forge".to_owned(),
            identity: "github:o/r#1".to_owned(),
            kind: "pull_request".to_owned(),
            project: "o/r".to_owned(),
            visibility,
            origin: None,
            routes,
        },
    }
}

fn routed(outcome: Routing) -> Routed {
    Routed {
        route: "chat".to_owned(),
        outcome,
        steps: 1,
    }
}

fn press() -> Happened {
    Happened {
        at: at(),
        run: RunKind::Server,
        did: Happening::Press {
            destination: "slack".to_owned(),
            workspace: Some("T0123456789".to_owned()),
            chat: "U0123456789".to_owned(),
            verb: Verb::Review,
            login: Some("octocat".to_owned()),
            signed_in: Some("octocat".to_owned()),
            job: Some("12".to_owned()),
            pull: Some(OnPull {
                host: "github.com".to_owned(),
                repository: "o/r".to_owned(),
                number: 7,
                head: Some("abc".to_owned()),
            }),
            answer: PressAnswer::Given,
        },
    }
}

fn sent() -> Happened {
    event(vec![routed(Routing::Sent)], Some(Visibility::Public))
}

fn of_repository(mut happened: Happened) -> Happened {
    if let Happening::Event { origin, .. } = &mut happened.did {
        *origin = Some(OfRepository {
            host: "github.com".to_owned(),
            repository: "o/r".to_owned(),
        });
    }
    happened
}

#[test]
fn an_event_s_entry_names_its_origin_s_host_and_repository_and_one_kept_without_them_still_reads() {
    let origin = crate::Origin {
        forge: "github".to_owned(),
        host: "github.com".to_owned(),
        owner: "o".to_owned(),
        repository: "o/r".to_owned(),
        id: "1296269".to_owned(),
        topics: vec!["cli".to_owned()],
        properties: std::collections::BTreeMap::new(),
        visibility: Visibility::Private,
        areas: None,
        source: None,
    };
    assert_eq!(
        OfRepository::of(&origin),
        OfRepository {
            host: "github.com".to_owned(),
            repository: "o/r".to_owned(),
        }
    );
    let named = serde_json::to_value(of_repository(sent())).unwrap();
    assert_eq!(
        named["did"]["origin"],
        json!({ "host": "github.com", "repository": "o/r" })
    );
    let earlier = r#"{"at":"2026-11-29T10:00:00Z","run":"poll","did":{"entry":"event","source":"forge","identity":"github:o/r#1","kind":"pull_request","project":"o/r","visibility":"public","routes":[{"route":"chat","outcome":{"outcome":"sent"},"steps":1}]}}"#;
    let read: Happened = serde_json::from_str(earlier).unwrap();
    assert_eq!(read, sent());
    assert_eq!(serde_json::to_string(&read).unwrap(), earlier);
    let mut unknown = named;
    unknown["did"]["origin"]["topics"] = json!(["cli"]);
    assert!(serde_json::from_value::<Happened>(unknown).is_err());
}

fn written_of(day: &ActivityDay) -> Value {
    serde_json::to_value(day).unwrap()
}

fn keys(value: &Value, into: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                into.insert(key.clone());
                keys(value, into);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys(item, into)),
        _ => {}
    }
}

#[test]
fn an_entry_holds_a_closed_list_of_fields_and_never_what_an_event_said() {
    let mut day = ActivityDay::of(at());
    for entry in [
        event(
            [
                Routing::Sent,
                Routing::Already,
                Routing::Unedited,
                Routing::Skipped {
                    why: "a reason".to_owned(),
                },
                Routing::Gathered { due: at() },
                Routing::Held { until: at() },
                Routing::Sealed { stopped: true },
                Routing::Stopped {
                    reason: Halted::RetryAfter,
                },
            ]
            .into_iter()
            .map(routed)
            .collect(),
            Some(Visibility::Public),
        ),
        of_repository(sent()),
        press(),
    ] {
        day.record(entry, ActivityBounds::MOST, None);
    }
    day.refusing(("sources.forge", Unadmitted::Replay), 3, at());
    let written = serde_json::to_value(&day).unwrap();
    let mut found = BTreeSet::new();
    keys(&written, &mut found);
    assert_eq!(
        found,
        [
            "day",
            "entries",
            "more",
            "at",
            "run",
            "did",
            "entry",
            "source",
            "identity",
            "kind",
            "project",
            "visibility",
            "origin",
            "routes",
            "route",
            "outcome",
            "steps",
            "why",
            "due",
            "until",
            "stopped",
            "reason",
            "destination",
            "workspace",
            "chat",
            "verb",
            "login",
            "signed_in",
            "job",
            "pull",
            "host",
            "repository",
            "number",
            "head",
            "answer",
            "refused",
            "to",
            "count",
            "last",
        ]
        .map(str::to_owned)
        .into_iter()
        .collect::<BTreeSet<_>>()
    );
    assert_eq!(serde_json::from_value::<ActivityDay>(written).unwrap(), day);
    assert_eq!(
        written_of(&day)["refused"],
        json!([{ "to": "sources.forge", "why": "replay", "count": 3, "last": "2026-11-29T10:00:00Z" }])
    );
    let mut extra = serde_json::to_value(press()).unwrap();
    extra["did"]["title"] = json!("what the event said");
    assert!(serde_json::from_value::<Happened>(extra).is_err());
}

#[test]
fn a_day_keeps_at_most_its_bound_and_counts_the_rest() {
    let mut day = ActivityDay::of(at());
    assert_eq!(day.day, "2026-11-29");
    for _ in 0..3 {
        day.record(sent(), 2, None);
    }
    assert_eq!((day.entries.len(), day.more), (2, 1));
    let mut one = ActivityDay::of(at());
    one.record(sent(), 2, None);
    let room = one.bytes();
    assert!(room > ActivityDay::REST + serde_json::to_vec(&one).unwrap().len());
    let mut bounded = ActivityDay::of(at());
    for _ in 0..3 {
        bounded.record(sent(), 2, Some(room));
    }
    assert_eq!((bounded.entries.len(), bounded.more), (1, 2));
    let mut none = ActivityDay::of(at());
    none.record(sent(), 2, Some(room - 1));
    assert_eq!((none.entries.len(), none.more), (0, 1));
    assert_eq!(
        ActivityBounds::default(),
        ActivityBounds {
            most: 2000,
            kept: SignedDuration::from_hours(14 * 24),
            refusals_every: SignedDuration::from_mins(1),
        }
    );
    assert_eq!(ActivityBounds::KEPT_ALLOWED.as_hours(), 365 * 24);
    assert_eq!(ActivityBounds::REFUSALS_EVERY_LONGEST.as_mins(), 60);
}

#[test]
fn an_entry_is_matched_by_its_outcomes_and_its_privacy() {
    let sent = event(vec![routed(Routing::Sent)], Some(Visibility::Public));
    assert_eq!(sent.outcomes(), ["sent"]);
    assert!(sent.public());
    assert!(!sent.stopped());
    let unrouted = event(Vec::new(), Some(Visibility::Private));
    assert_eq!(unrouted.outcomes(), [UNROUTED]);
    assert!(!unrouted.public());
    assert!(!event(Vec::new(), None).public());
    for stopped in [
        Routing::Stopped {
            reason: Halted::Store,
        },
        Routing::Sealed { stopped: true },
    ] {
        assert!(event(vec![routed(stopped)], None).stopped());
    }
    assert!(!event(vec![routed(Routing::Sealed { stopped: false })], None).stopped());
    assert_eq!(press().outcomes(), ["given"]);
    assert!(!press().public());
    assert!(!press().stopped());
    assert_eq!(
        RunKind::ALL.map(RunKind::name),
        ["announce", "poll", "round", "server", "merge"]
    );
    for run in RunKind::ALL {
        assert_eq!(
            serde_json::to_value(run).unwrap(),
            json!(run.name()),
            "{run:?}"
        );
    }
}

#[test]
fn every_name_status_matches_is_the_name_the_record_writes() {
    let mut named = Vec::new();
    let answers = [
        PressAnswer::Given,
        PressAnswer::Unknown,
        PressAnswer::Destination,
        PressAnswer::Workspace,
        PressAnswer::Post,
        PressAnswer::Expired,
        PressAnswer::Unpeopled,
        PressAnswer::Unavailable,
        PressAnswer::Confirming,
        PressAnswer::SigningIn,
        PressAnswer::Unsigned,
        PressAnswer::Unfinished,
        PressAnswer::Differs,
        PressAnswer::InHand,
        PressAnswer::Refused,
        PressAnswer::Done,
        PressAnswer::HandingOver,
        PressAnswer::Unowned,
    ];
    for answer in answers {
        assert_eq!(serde_json::to_value(answer).unwrap(), json!(answer.name()));
    }
    for reason in [
        Halted::RetryAfter,
        Halted::Refused,
        Halted::Unreachable,
        Halted::Unread,
        Halted::Store,
        Halted::Template,
        Halted::Marker,
        Halted::Offer,
        Halted::Proof,
        Halted::Source,
        Halted::RateLimited,
        Halted::Limit,
    ] {
        assert_eq!(serde_json::to_value(reason).unwrap(), json!(reason.name()));
    }
    for why in [Unadmitted::Unverified, Unadmitted::Replay] {
        assert_eq!(serde_json::to_value(why).unwrap(), json!(why.name()));
    }
    for (unbound, answer) in [
        (crate::Unbound::Unknown, PressAnswer::Unknown),
        (crate::Unbound::Destination, PressAnswer::Destination),
        (crate::Unbound::Workspace, PressAnswer::Workspace),
        (crate::Unbound::Post, PressAnswer::Post),
        (crate::Unbound::Expired, PressAnswer::Expired),
    ] {
        assert_eq!(PressAnswer::from(unbound), answer);
    }
    for routing in [
        Routing::Sent,
        Routing::Already,
        Routing::Unedited,
        Routing::Skipped { why: String::new() },
        Routing::Gathered { due: at() },
        Routing::Held { until: at() },
        Routing::Quieted { until: at() },
        Routing::Sealed { stopped: false },
        Routing::Stopped {
            reason: Halted::Proof,
        },
    ] {
        assert_eq!(
            serde_json::to_value(&routing).unwrap()["outcome"],
            json!(routing.name())
        );
        named.push(routing.name());
    }
    named.push(UNROUTED);
    named.extend(answers.map(PressAnswer::name));
    named.extend([Unadmitted::Unverified, Unadmitted::Replay].map(Unadmitted::name));
    assert_eq!(named, OUTCOMES);
}

#[test]
fn refusals_are_counted_apart_from_the_entries_by_where_they_were_sent_and_why() {
    let mut day = ActivityDay::of(at());
    day.record(sent(), 1, None);
    let later: Timestamp = "2026-11-29T11:00:00Z".parse().unwrap();
    day.refusing(("sources.forge", Unadmitted::Unverified), 1000, later);
    day.refusing(("sources.forge", Unadmitted::Unverified), 1, at());
    day.refusing(("sources.forge", Unadmitted::Replay), 2, at());
    day.refusing(("apps.ci", Unadmitted::Unverified), 1, at());
    assert_eq!((day.entries, day.more), (vec![sent()], 0));
    assert_eq!(
        day.refused,
        [
            RefusedRequests {
                to: "sources.forge".to_owned(),
                why: Unadmitted::Unverified,
                count: 1001,
                last: later,
            },
            RefusedRequests {
                to: "sources.forge".to_owned(),
                why: Unadmitted::Replay,
                count: 2,
                last: at(),
            },
            RefusedRequests {
                to: "apps.ci".to_owned(),
                why: Unadmitted::Unverified,
                count: 1,
                last: at(),
            },
        ]
    );
    let mut full = ActivityDay::of(at());
    full.refusing(("inbox", Unadmitted::Replay), u64::MAX, at());
    full.refusing(("inbox", Unadmitted::Replay), 1, at());
    assert_eq!(full.refused[0].count, u64::MAX);
}

#[test]
fn each_outcome_is_said_with_when_why_and_how_many_steps_landed() {
    let due: Timestamp = "2027-01-15T12:00:00Z".parse().unwrap();
    let unlanded = |outcome| Routed {
        steps: 0,
        ..routed(outcome)
    };
    for (outcome, said) in [
        (
            Routing::Skipped {
                why: "a reason".to_owned(),
            },
            "skipped: a reason",
        ),
        (
            Routing::Gathered { due },
            "gathered, due 2027-01-15T12:00:00Z",
        ),
        (
            Routing::Held { until: due },
            "held until 2027-01-15T12:00:00Z",
        ),
        (
            Routing::Quieted { until: due },
            "held for quiet hours until 2027-01-15T12:00:00Z",
        ),
        (Routing::Sealed { stopped: true }, "sealed, stopped"),
        (Routing::Sealed { stopped: false }, "sealed"),
        (Routing::Unedited, "unedited"),
    ] {
        assert_eq!(unlanded(outcome).said(), said);
    }
    let landed = Routed {
        steps: 2,
        ..routed(Routing::Stopped {
            reason: Halted::Store,
        })
    };
    assert_eq!(landed.said(), "stopped: store (2 landed)");
}
