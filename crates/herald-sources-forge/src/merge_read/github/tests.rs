use herald_core::Permission;
use herald_core::merging::{Check, CheckState, Enter, EnteredBy, Rule, RuleMark, Vouches};
use lunarlight_http::Response;
use serde_json::{Value, json};

use super::super::tests::whole::{
    B1, H1, H2, H3, H9, hub_branch, hub_comment, hub_event, hub_label, hub_pull, hub_repository,
    hub_review, hub_user, with,
};
use super::super::tests::{
    LABEL, approved_by, at, at_second, base, branched, branched_at, chat_mark, entered,
    entered_chat, entered_least, entered_ruled, entry, ok, pages, proved, reader, refused, stamp,
};
use super::*;
use crate::Forge;

fn pull(head: &str) -> Value {
    let fork = json!({ "ref": "feature", "sha": head, "repo": { "id": 9, "full_name": "fork/r" } });
    json!([with(
        hub_pull(1, head),
        &json!({ "head": fork, "labels": [hub_label(LABEL)] }),
    )])
}

fn labeled(event: &str, login: &str, minute: u32) -> Value {
    hub_event(event, &hub_user(login, 2), minute)
}

/// What GitHub says the person holding `permissions` may do, under the
/// name of the role `role`.
fn permitted(role: &str, permissions: &Value) -> Value {
    json!({ "permission": role, "role_name": role, "user": with(hub_user("w", 2), &json!({ "permissions": permissions })) })
}

fn writer() -> Value {
    permitted("write", &json!({ "pull": true, "push": true }))
}

fn pushed(before: &str, minute: u32) -> Value {
    json!({ "id": minute, "node_id": "A", "before": before, "after": H9, "ref": "refs/heads/feature", "timestamp": stamp(minute), "activity_type": "push", "actor": hub_user("author", 1) })
}

#[test]
fn a_label_a_writer_added_stands_on_the_head_github_records_then() {
    let read = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([
                labeled("labeled", "w", 10),
                hub_event("labeled", &Value::Null, 11)
            ])),
            ok(&writer()),
            ok(&json!([pushed(H1, 5)])),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(read.len(), 1);
    let entered = &read[0];
    assert_eq!(entered.gesture.by, "w");
    assert_eq!(entered.gesture.at, at(10));
    assert_eq!(entered.gesture.head.as_deref(), Some(H2));
    assert_eq!(entered.gesture.role, Some(Permission::Write));
    assert_eq!(entered.arrived, Some(at(5)));
    assert!(entered.whole);
}

#[test]
fn a_push_after_the_label_leaves_the_gesture_on_the_head_it_was_made_on() {
    let read = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H3)),
            ok(&json!([labeled("labeled", "w", 10)])),
            ok(&writer()),
            ok(&json!([pushed(H2, 20), pushed(H1, 5)])),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(read[0].gesture.head.as_deref(), Some(H2));
    assert_eq!(read[0].head, H3);
}

#[test]
fn a_label_removed_by_a_deleted_account_still_takes_the_gesture_out() {
    let ghost = |event: &str, minute: u32| hub_event(event, &Value::Null, minute);
    let read = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([
                labeled("labeled", "w", 10),
                ghost("unlabeled", 11),
                ghost("labeled", 12)
            ])),
            ok(&writer()),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(read, []);
}

#[test]
fn a_label_removed_or_added_by_a_reader_queues_nothing() {
    let removed = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([
                labeled("labeled", "w", 10),
                labeled("unlabeled", "x", 12)
            ])),
            ok(&writer()),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(removed, []);
    let reader_only = permitted("triage", &json!({ "pull": true, "triage": true }));
    let triaged = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([labeled("labeled", "t", 10)])),
            ok(&reader_only),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(triaged, []);
}

#[test]
fn a_label_removed_past_the_events_herald_reads_is_never_read_as_standing() {
    let mut answers = vec![ok(&pull(H2))];
    answers.extend(pages(5, 100, |index| {
        if index == 0 {
            labeled("labeled", "w", 10)
        } else {
            json!({ "id": index, "event": "mentioned", "actor": hub_user("m", 3), "created_at": stamp(11) })
        }
    }));
    answers.push(ok(&writer()));
    answers.push(ok(&json!([])));
    let read = entered(Forge::GitHub, answers, &Enter::default()).unwrap();
    assert_eq!(read.len(), 1);
    assert!(!read[0].whole);
}

#[test]
fn a_comment_cancel_counts_from_its_author_a_writer_or_the_one_who_queued() {
    let enter = Enter::Comment("/merge".to_owned());
    let comment =
        |login: &str, body: &str, minute: u32| hub_comment(&hub_user(login, 2), body, minute);
    let stranger = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([
                comment("w", "/merge", 10),
                comment("s", "/merge cancel", 11)
            ])),
            ok(&writer()),
            refused(404),
            ok(&json!([])),
        ],
        &enter,
    )
    .unwrap();
    assert_eq!(stranger.len(), 1);
    let by_author = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([
                comment("w", "/merge", 10),
                comment("author", "/merge cancel", 11)
            ])),
            ok(&writer()),
        ],
        &enter,
    )
    .unwrap();
    assert_eq!(by_author, []);
}

#[test]
fn a_gesture_counts_only_from_one_who_holds_the_least_role_the_queue_asks() {
    let maintainer = permitted(
        "maintain",
        &json!({ "pull": true, "push": true, "maintain": true }),
    );
    let asked = |role: &Value| {
        entered_least(
            Forge::GitHub,
            vec![
                ok(&pull(H2)),
                ok(&json!([labeled("labeled", "w", 10)])),
                ok(role),
                ok(&json!([])),
            ],
            (&Enter::default(), Permission::Maintain, Vouches::Gesture),
        )
        .unwrap()
    };
    assert_eq!(asked(&writer()), []);
    let held = asked(&maintainer);
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].gesture.role, Some(Permission::Maintain));
}

#[test]
fn a_new_command_after_a_push_vouches_for_the_head_then() {
    let enter = Enter::Comment("/merge".to_owned());
    let comment = |minute: u32| hub_comment(&hub_user("w", 2), "/merge", minute);
    let read = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([comment(10), comment(20)])),
            ok(&writer()),
            ok(&json!([pushed(H1, 15)])),
        ],
        &enter,
    )
    .unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].gesture.at, at(20));
    assert_eq!(read[0].gesture.head.as_deref(), Some(H2));
}

#[test]
fn a_head_is_proved_from_its_comparison_merge_state_runs_and_statuses() {
    let answers = |runs_total: usize| {
        vec![
            ok(&json!({ "status": "ahead", "ahead_by": 1, "behind_by": 0, "commits": [] })),
            ok(&with(
                hub_pull(1, H2),
                &json!({ "mergeable_state": "clean" }),
            )),
            ok(&json!({"total_count": runs_total, "check_runs": [
                {"id": 1, "name": "test", "status": "completed", "conclusion": "success"},
                {"id": 1, "name": "lint", "status": "in_progress", "conclusion": null},
                {"id": 1, "name": "old", "status": "completed", "conclusion": "stale"}
            ]})),
            ok(&json!({"total_count": 3, "statuses": [
                {"id": 1, "context": "ci/x", "state": "error"},
                {"id": 1, "context": "ci/y", "state": "pending"},
                {"id": 1, "context": "ci/z", "state": "success"}
            ]})),
        ]
    };
    let read = proved(
        Forge::GitHub,
        answers(3),
        (&entry(H2), &base(&["test"], true)),
    )
    .unwrap();
    assert!(read.whole);
    assert!(read.up_to_date);
    assert_eq!(read.mergeable, Some(true));
    assert_eq!(read.required, ["test"]);
    let named = |name: &str, state| Check {
        name: name.to_owned(),
        state,
    };
    assert_eq!(
        read.checks,
        [
            named("test", CheckState::Passed),
            named("lint", CheckState::Pending),
            named("old", CheckState::Failed),
            named("ci/x", CheckState::Failed),
            named("ci/y", CheckState::Pending),
            named("ci/z", CheckState::Passed)
        ]
    );
    let partial = proved(Forge::GitHub, answers(4), (&entry(H2), &base(&[], true))).unwrap();
    assert!(!partial.whole);
    let unread_base = proved(Forge::GitHub, answers(3), (&entry(H2), &base(&[], false))).unwrap();
    assert!(!unread_base.whole);
    for (merged, clean) in [
        (
            json!({"mergeable": true, "mergeable_state": "dirty"}),
            Some(false),
        ),
        (
            json!({"mergeable": true, "mergeable_state": "clean"}),
            Some(true),
        ),
        (json!({"mergeable_state": "clean"}), None),
    ] {
        let mut asked = answers(3);
        asked[1] = ok(&with(hub_pull(1, H2), &merged));
        let read = proved(Forge::GitHub, asked, (&entry(H2), &base(&[], true))).unwrap();
        assert_eq!(read.clean, clean, "{merged}");
    }
}

#[test]
fn github_s_merge_states_say_whether_it_merges() {
    let states = [
        "clean",
        "has_hooks",
        "unstable",
        "dirty",
        "blocked",
        "draft",
        "behind",
        "unknown",
    ];
    let said: Vec<Option<bool>> = states.iter().map(|state| mergeable(Some(state))).collect();
    let (yes, no) = (Some(true), Some(false));
    assert_eq!(said, [yes, yes, yes, no, no, no, None, None]);
    assert_eq!(mergeable(None), None);
}

#[test]
fn a_branch_s_required_checks_come_from_its_protection_and_rulesets() {
    let answers = |protected: bool, rules: Value| {
        let protection = json!({ "protected": protected, "protection": {
            "enabled": protected,
            "required_status_checks": { "contexts": ["a"], "checks": [{ "context": "b", "app_id": null }] }
        }});
        vec![
            ok(&with(
                hub_repository(),
                &json!({ "visibility": "internal", "private": true }),
            )),
            ok(&rules),
            ok(&with(hub_branch(B1), &protection)),
            ok(&rules),
        ]
    };
    let queued = json!([
        {"type": "merge_queue", "parameters": {"merge_method": "SQUASH"}},
        {"type": "required_status_checks", "parameters": {"required_status_checks": [{"context": "c"}, {"context": "a"}]}}
    ]);
    let read = branched(Forge::GitHub, answers(true, queued)).unwrap();
    assert_eq!(read.visibility, herald_core::Visibility::Internal);
    assert_eq!(read.head, B1);
    assert_eq!(read.required, ["a", "b", "c"]);
    assert_eq!(read.queue, Some(true));
    assert!(read.whole);
    let classic = branched(Forge::GitHub, answers(true, json!([]))).unwrap();
    assert_eq!(classic.queue, None);
    let open = branched(Forge::GitHub, answers(false, json!([]))).unwrap();
    assert_eq!(open.queue, Some(false));
    let checked = json!([{"type": "required_status_checks", "parameters": {"required_status_checks": [{"context": "c"}]}}]);
    let unqueued = branched(Forge::GitHub, answers(false, checked)).unwrap();
    assert_eq!(unqueued.queue, Some(false));
}

#[test]
fn a_branch_says_why_github_hands_nothing_to_a_queue_and_by_which_method_its_queue_merges() {
    let repository = |kind: &str, private: bool| {
        let owner = json!({ "login": "o", "id": 2, "type": kind });
        ok(&with(
            hub_repository(),
            &json!({ "private": private, "owner": owner }),
        ))
    };
    let found = |protected: bool| ok(&with(hub_branch(B1), &json!({ "protected": protected })));
    let unruled = || ok(&json!([]));
    let read = |at: Option<&str>, answers: Vec<Response>| {
        branched_at((Forge::GitHub, at), answers).unwrap()
    };
    let personal = read(
        None,
        vec![repository("User", false), unruled(), found(true), unruled()],
    );
    assert_eq!(personal.queue, Some(false));
    assert_eq!(personal.queued.unhanded.as_deref(), Some(PERSONAL));
    for (at, private, why) in [
        (None, true, PRIVATE),
        (None, false, RULELESS),
        (Some("https://api.acme.ghe.com"), true, RULELESS),
    ] {
        let answers = vec![
            repository("Organization", private),
            unruled(),
            found(false),
            unruled(),
        ];
        assert_eq!(read(at, answers).queued.unhanded.as_deref(), Some(why));
    }
    let classic = read(
        None,
        vec![
            repository("Organization", true),
            unruled(),
            found(true),
            unruled(),
        ],
    );
    assert_eq!((classic.queue, classic.queued.unhanded), (None, None));
    let rule = |method: &str| {
        ok(&json!([{"type": "merge_queue", "parameters": {"merge_method": method}}]))
    };
    for (named, method) in [
        ("MERGE", Some(Method::Merge)),
        ("SQUASH", Some(Method::Squash)),
        ("REBASE", Some(Method::Rebase)),
        ("OCTOPUS", None),
    ] {
        let queued = read(
            None,
            vec![
                repository("Organization", false),
                rule(named),
                found(true),
                rule(named),
            ],
        );
        assert_eq!(
            queued.queued,
            Queued {
                unhanded: None,
                only: true,
                method,
            }
        );
    }
    let server = Some("https://ghe.example/api/v3");
    let mutations = |names: &[&str]| {
        let fields: Vec<Value> = names.iter().map(|name| json!({"name": name})).collect();
        ok(&json!({"data": {"__type": {"fields": fields}}}))
    };
    let on_server = |listed: Response| {
        branched_at(
            (Forge::GitHub, server),
            vec![
                repository("Organization", true),
                rule("MERGE"),
                found(true),
                rule("MERGE"),
                listed,
            ],
        )
    };
    let takes = on_server(mutations(&["mergePullRequest", "enqueuePullRequest"])).unwrap();
    assert_eq!(takes.queued.unhanded, None);
    let lacks = on_server(mutations(&["mergePullRequest"])).unwrap();
    assert_eq!(lacks.queued.unhanded.as_deref(), Some(UNENQUEUED));
    assert_eq!(lacks.queue, Some(true));
    assert!(on_server(ok(&json!({"errors": [{"message": "no"}]}))).is_err());
}

fn reviewed(login: &str, state: &str, commit: &str) -> Value {
    hub_review(&hub_user(login, 3), state, commit)
}

#[test]
fn a_writer_s_last_review_approving_the_head_approves_it() {
    let approve = reviewed("r", "APPROVED", H2);
    let read = |reviews: Value, role: Value| {
        approved_by(
            Forge::GitHub,
            vec![ok(&reviews), ok(&role)],
            Permission::Write,
        )
        .unwrap()
    };
    let reader_only = permitted("read", &json!({ "pull": true }));
    assert_eq!(read(json!([approve.clone()]), writer()), (true, true));
    assert_eq!(read(json!([approve.clone()]), reader_only), (false, true));
    assert_eq!(
        read(json!([reviewed("r", "APPROVED", H1)]), writer()),
        (false, true)
    );
    for after in ["DISMISSED", "CHANGES_REQUESTED", "SOMETHING_NEW"] {
        let reviews = json!([approve.clone(), reviewed("r", after, H2)]);
        assert_eq!(read(reviews, writer()), (false, true));
    }
    let commented = json!([approve.clone(), reviewed("r", "COMMENTED", H2)]);
    assert_eq!(read(commented, writer()), (true, true));
    let above = approved_by(
        Forge::GitHub,
        vec![ok(&json!([approve])), ok(&writer())],
        Permission::Maintain,
    )
    .unwrap();
    assert_eq!(above, (false, true));
}

#[test]
fn an_approved_queue_reads_each_entry_s_reviews_whole_or_never_stands() {
    let asked = |reviews: Vec<Response>| {
        let mut answers = vec![
            ok(&pull(H2)),
            ok(&json!([labeled("labeled", "w", 10)])),
            ok(&writer()),
            ok(&json!([])),
        ];
        answers.extend(reviews);
        entered_least(
            Forge::GitHub,
            answers,
            (&Enter::default(), Permission::Write, Vouches::Approved),
        )
        .unwrap()
    };
    let approved = asked(vec![ok(&json!([reviewed("w", "APPROVED", H2)]))]);
    assert!(approved[0].approved);
    assert!(approved[0].whole);
    let partial = asked(pages(5, 100, |_| reviewed("x", "COMMENTED", H2)));
    assert!(!partial[0].approved);
    assert!(!partial[0].whole);
    let unasked = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([labeled("labeled", "w", 10)])),
            ok(&writer()),
            ok(&json!([])),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert!(!unasked[0].approved);
    assert!(unasked[0].whole);
}

#[test]
fn a_comment_naming_a_commit_stands_where_the_pushes_cannot_be_read() {
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let read = entered(
        Forge::GitHub,
        vec![
            ok(&pull(sha)),
            ok(&json!([hub_comment(
                &hub_user("w", 2),
                &format!("/merge {sha}"),
                10
            )])),
            ok(&writer()),
            refused(404),
        ],
        &Enter::Comment("/merge".to_owned()),
    )
    .unwrap();
    assert_eq!(read[0].gesture.named.as_deref(), Some(sha));
    assert_eq!(read[0].gesture.head, None);
}

#[test]
fn github_s_activity_places_a_gesture_only_after_a_push_it_lists() {
    let read = |pushes: Value| {
        entered(
            Forge::GitHub,
            vec![
                ok(&pull(H2)),
                ok(&json!([labeled("labeled", "w", 10)])),
                ok(&writer()),
                ok(&pushes),
            ],
            &Enter::default(),
        )
        .unwrap()
    };
    assert_eq!(read(json!([]))[0].gesture.head, None);
    assert_eq!(
        read(json!([pushed(H1, 5)]))[0].gesture.head.as_deref(),
        Some(H2)
    );
}

#[test]
fn an_event_on_the_label_that_neither_adds_nor_removes_it_is_no_mark() {
    let read = entered(
        Forge::GitHub,
        vec![
            ok(&pull(H2)),
            ok(&json!([
                labeled("labeled", "w", 10),
                labeled("renamed", "w", 12)
            ])),
            ok(&writer()),
            ok(&json!([pushed(H1, 5)])),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].gesture.at, at(10));
}

#[test]
fn a_pull_request_whose_head_repository_is_gone_has_no_head_on_record() {
    let mut gone = pull(H2);
    gone[0]["head"]["repo"] = Value::Null;
    let read = entered(
        Forge::GitHub,
        vec![
            ok(&gone),
            ok(&json!([labeled("labeled", "w", 10)])),
            ok(&writer()),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(read[0].gesture.head, None);
    assert_eq!(read[0].arrived, None);
}

#[test]
fn a_push_github_stamps_within_the_skew_before_a_label_counts_as_after_it() {
    let read = |second: u32| {
        entered(
            Forge::GitHub,
            vec![
                ok(&pull(H3)),
                ok(&json!([with(
                    labeled("labeled", "w", 10),
                    &json!({ "created_at": at_second(10, second).to_string() }),
                )])),
                ok(&writer()),
                ok(&json!([pushed(H2, 10), pushed(H1, 5)])),
            ],
            &Enter::default(),
        )
        .unwrap()
    };
    assert_eq!(read(5)[0].gesture.head.as_deref(), Some(H2));
    assert_eq!(read(6)[0].gesture.head.as_deref(), Some(H3));
}

#[test]
fn a_chat_gesture_herald_keeps_stands_as_a_forge_gesture_on_the_head_its_post_named() {
    let chat = std::collections::BTreeMap::from([(1, vec![chat_mark(70, "w", (10, true))])]);
    let (_, read) = entered_chat(
        Forge::GitHub,
        vec![ok(&pull(H2)), ok(&writer()), ok(&json!([pushed(H1, 5)]))],
        &chat,
    );
    let read = read.unwrap();
    assert_eq!(read.len(), 1);
    let gesture = &read[0].gesture;
    assert_eq!(
        (gesture.id, gesture.by.as_str(), gesture.at),
        (70, "w", at(10))
    );
    assert_eq!(gesture.named.as_deref(), Some(H2));
    assert_eq!(gesture.role, Some(Permission::Write));
    assert!(read[0].whole);
    let out = std::collections::BTreeMap::from([(
        1,
        vec![
            chat_mark(70, "w", (10, true)),
            chat_mark(71, "w", (12, false)),
        ],
    )]);
    let (_, read) = entered_chat(Forge::GitHub, vec![ok(&pull(H2)), ok(&writer())], &out);
    assert_eq!(read.unwrap(), []);
    let elsewhere = std::collections::BTreeMap::from([(2, vec![chat_mark(70, "w", (10, true))])]);
    let (http, read) = entered_chat(Forge::GitHub, vec![ok(&pull(H2))], &elsewhere);
    assert_eq!(read.unwrap(), []);
    assert_eq!(http.requests().len(), 1);
}

#[test]
fn a_rule_s_mark_herald_keeps_stands_as_a_gesture_of_the_queue_s_least_role_unasked() {
    let rule: Rule = serde_json::from_value(json!({
        "name": "deps",
        "labels": { "any": ["dependencies"] }
    }))
    .unwrap();
    let rules = std::collections::BTreeMap::from([(
        1,
        vec![RuleMark {
            id: 10,
            rule: "deps".to_owned(),
            head: H2.to_owned(),
            at: at(10),
            into: true,
        }],
    )]);
    let read = entered_ruled(
        Forge::GitHub,
        vec![ok(&pull(H2)), ok(&json!([pushed(H1, 5)]))],
        (Enter::Rule(Box::new(rule)), &rules),
    )
    .unwrap();
    assert_eq!(read.len(), 1);
    let gesture = &read[0].gesture;
    assert_eq!(
        (gesture.id, gesture.by.as_str(), gesture.at),
        (10, "rule:deps", at(10))
    );
    assert_eq!(gesture.role, Some(Permission::Write));
    assert_eq!(gesture.entered_by, EnteredBy::Rule("deps".to_owned()));
}

/// What a head whose checks are answered with `checks` proves.
fn checked(checks: Vec<Response>) -> Result<Proved, Unpolled> {
    let compared = json!({ "status": "identical", "ahead_by": 0, "behind_by": 0, "commits": [] });
    let mut answers = vec![ok(&compared), ok(&hub_pull(1, H2))];
    answers.extend(checks);
    proved(Forge::GitHub, answers, (&entry(H2), &base(&[], true)))
}

#[test]
fn check_runs_or_statuses_github_shows_none_of_prove_nothing() {
    let runs = ok(&json!({ "total_count": 0, "check_runs": [] }));
    for (answers, unfound) in [
        (vec![refused(404)], "head's check runs"),
        (vec![runs.clone(), refused(404)], "head's statuses"),
    ] {
        assert_eq!(
            checked(answers).unwrap_err().into_reason(),
            format!("the forge found no {unfound}")
        );
    }
    let statuses = ok(&json!({ "state": "pending", "total_count": 0, "statuses": [] }));
    assert!(checked(vec![runs, statuses]).unwrap().whole);
}

#[test]
fn a_status_in_a_state_herald_does_not_know_fails_and_a_run_not_done_waits() {
    let runs = json!({ "total_count": 2, "check_runs": [
        { "id": 1, "name": "done", "status": "completed", "conclusion": null },
        { "id": 2, "name": "early", "status": "in_progress", "conclusion": "success" }
    ]});
    let statuses = json!({ "state": "pending", "total_count": 1, "statuses": [
        { "id": 3, "context": "ci/new", "state": "something_new" }
    ]});
    let states: Vec<CheckState> = checked(vec![ok(&runs), ok(&statuses)])
        .unwrap()
        .checks
        .into_iter()
        .map(|check| check.state)
        .collect();
    assert_eq!(
        states,
        [CheckState::Failed, CheckState::Pending, CheckState::Failed]
    );
}

#[test]
fn a_neutral_or_skipped_check_run_passes_and_one_cancelled_or_out_of_time_fails() {
    for (conclusion, state) in [
        ("neutral", CheckState::Passed),
        ("skipped", CheckState::Passed),
        ("cancelled", CheckState::Failed),
        ("timed_out", CheckState::Failed),
    ] {
        let runs = json!({ "total_count": 1, "check_runs": [
            { "id": 1, "name": "test", "status": "completed", "conclusion": conclusion }
        ]});
        let statuses = json!({ "state": "pending", "total_count": 0, "statuses": [] });
        let proved = checked(vec![ok(&runs), ok(&statuses)]).unwrap();
        let states: Vec<CheckState> = proved.checks.iter().map(|check| check.state).collect();
        assert_eq!(states, [state], "{conclusion}");
    }
}

#[test]
fn a_branch_s_rules_cut_or_not_shown_are_never_taken_for_every_rule() {
    let read = |rules: Vec<Response>| {
        let mut answers = vec![ok(&hub_repository())];
        answers.extend(rules);
        branched(Forge::GitHub, answers)
    };
    let rule = |_| json!({ "type": "deletion", "ruleset_id": 1 });
    let mut cut = pages(5, 100, rule);
    cut.push(ok(&hub_branch(B1)));
    cut.extend(pages(5, 100, rule));
    assert!(!read(cut).unwrap().whole);
    assert_eq!(
        read(vec![ok(&json!({}))]).unwrap_err().into_reason(),
        "the forge's listing of a branch's rules is not one herald reads"
    );
    let hidden = read(vec![refused(404)]).unwrap_err().into_reason();
    assert!(
        hidden.starts_with("the forge refused a branch's rules"),
        "{hidden}"
    );
    let gone = read(vec![ok(&json!([])), ok(&hub_branch(B1)), refused(404)]);
    assert_eq!(
        gone.unwrap_err().into_reason(),
        "the forge found no branch's rules"
    );
    let headless = with(hub_branch(B1), &json!({ "commit": null }));
    let unheaded = read(vec![ok(&json!([])), ok(&headless), ok(&json!([]))]);
    assert_eq!(
        unheaded.unwrap_err().into_reason(),
        "the forge found no head of the branch"
    );
}

#[test]
fn a_branch_s_rules_out_of_reach_limited_or_failed_stop_the_read_each_as_what_it_is() {
    let read = |rules: Vec<Response>| {
        let mut answers = vec![ok(&hub_repository())];
        answers.extend(rules);
        branched(Forge::GitHub, answers).unwrap_err()
    };
    let unreached = read(Vec::new());
    assert!(
        matches!(unreached, Unpolled::Unreachable(ref why) if why == "the forge's listing of a branch's rules could not be reached"),
        "{unreached:?}"
    );
    let limited = read(vec![refused(429)]);
    assert!(
        matches!(limited, Unpolled::RateLimited { .. }),
        "{limited:?}"
    );
    let failed = read(vec![refused(500)]);
    assert!(
        matches!(failed, Unpolled::Answered { status: 500, .. }),
        "{failed:?}"
    );
}

#[test]
fn a_person_s_role_github_names_without_what_they_may_do_is_unsaid() {
    let named = json!({ "permission": "admin", "role_name": "admin", "user": hub_user("w", 2) });
    let http = herald_testing::ScriptedHttp::new(vec![ok(&named)]);
    let actor = Actor {
        login: "w".to_owned(),
        id: Some(2),
    };
    let role = pollster::block_on(role(&reader(Forge::GitHub), &http, &actor));
    assert_eq!(role.unwrap(), Holds::Unsaid);
}

#[test]
fn a_person_s_role_github_refuses_names_the_credential_and_its_rate_limit_stops_the_read() {
    let asked = |status: u16| {
        let http = herald_testing::ScriptedHttp::new(vec![refused(status)]);
        let actor = Actor {
            login: "w".to_owned(),
            id: Some(2),
        };
        pollster::block_on(role(&reader(Forge::GitHub), &http, &actor))
    };
    let refused = asked(403).unwrap_err().into_reason();
    assert!(
        refused.starts_with("the forge refused a person's role: a merge queue reads with"),
        "{refused}"
    );
    let limited = asked(429).unwrap_err();
    assert!(matches!(limited, Unpolled::RateLimited(_)), "{limited:?}");
    let failed = asked(500).unwrap_err().into_reason();
    assert_eq!(failed, "a person's role was answered with 500");
    assert_eq!(asked(404).unwrap(), Holds::Nothing);
}
