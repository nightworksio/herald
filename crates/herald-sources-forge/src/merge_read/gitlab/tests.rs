use herald_core::Permission;
use herald_core::merging::{Check, CheckState, Enter};
use lunarlight_http::Response;
use serde_json::{Value, json};

use super::super::tests::whole::{
    B1, H0, H1, H2, H3, lab_branch, lab_merge, lab_note, lab_project, lab_user, sha, with,
};
use super::super::tests::{
    LABEL, approved_by, approved_within, at, at_second, base, branched, chat_mark, entered,
    entered_chat, entered_least, entry, ok, pages, proved, refused, stamp,
};
use super::*;
use crate::Forge;

fn merge(head: &str) -> Value {
    json!([with(lab_merge(7, head), &json!({ "labels": [LABEL] }))])
}

fn label_event(action: &str, id: u64, minute: u32) -> Value {
    labelled(action, &lab_user(&format!("u{id}"), id), minute)
}

fn labelled(action: &str, user: &Value, minute: u32) -> Value {
    json!({ "id": minute, "user": user, "created_at": stamp(minute), "resource_type": "MergeRequest", "resource_id": 1007, "label": { "id": 5, "name": LABEL }, "action": action })
}

fn version(head: &str, minute: u32) -> Value {
    json!({ "id": minute, "head_commit_sha": head, "base_commit_sha": B1, "created_at": stamp(minute), "state": "collected" })
}

/// A member of the project at `level`.
fn member(level: u64) -> Value {
    with(lab_user("w", 2), &json!({ "access_level": level }))
}

/// GitLab's own note of what the account `r` did at `noted`.
fn noted(body: &str, at: &str) -> Value {
    with(
        lab_note(&lab_user("r", 7), body, 30),
        &json!({ "created_at": at, "updated_at": at, "system": true }),
    )
}

/// The merge request 1 with the members `changed` says, as one read on its
/// own.
fn detailed(changed: &Value) -> Response {
    ok(&with(lab_merge(1, H1), changed))
}

#[test]
fn a_label_a_developer_added_stands_on_the_version_gitlab_records_then() {
    let read = entered(
        Forge::GitLab,
        vec![
            ok(&merge(H3)),
            ok(&json!([label_event("add", 2, 10)])),
            ok(&member(30)),
            ok(&json!([version(H3, 20), version(H1, 1), version(H2, 5)])),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].gesture.by, "u2");
    assert_eq!(read[0].gesture.role, Some(Permission::Write));
    assert_eq!(read[0].gesture.head.as_deref(), Some(H2));
    assert_eq!(read[0].arrived, Some(at(20)));
    assert!(read[0].whole);
}

#[test]
fn a_label_by_a_reporter_or_a_non_member_queues_nothing() {
    for answer in [ok(&member(20)), refused(404)] {
        let read = entered(
            Forge::GitLab,
            vec![
                ok(&merge(H1)),
                ok(&json!([label_event("add", 2, 10)])),
                answer,
            ],
            &Enter::default(),
        )
        .unwrap();
        assert_eq!(read, []);
    }
}

#[test]
fn a_label_removed_past_the_events_herald_reads_is_never_read_as_standing() {
    let mut answers = vec![ok(&merge(H1))];
    answers.extend(pages(5, 100, |index| {
        if index == 0 {
            label_event("add", 2, 10)
        } else {
            with(
                labelled("add", &Value::Null, 11),
                &json!({ "label": { "id": 6, "name": "other" } }),
            )
        }
    }));
    answers.push(ok(&member(40)));
    answers.push(ok(&json!([version(H1, 1)])));
    let read = entered(Forge::GitLab, answers, &Enter::default()).unwrap();
    assert_eq!(read.len(), 1);
    assert!(!read[0].whole);
}

#[test]
fn gitlab_s_own_notes_are_no_comment() {
    let note = |body: &str, system: bool| {
        with(
            lab_note(&lab_user("w", 2), body, 10),
            &json!({ "system": system }),
        )
    };
    let read = entered(
        Forge::GitLab,
        vec![ok(&merge(H1)), ok(&json!([note("/merge", true)]))],
        &Enter::Comment("/merge".to_owned()),
    )
    .unwrap();
    assert_eq!(read, []);
}

#[test]
fn a_merge_request_is_proved_from_its_divergence_state_and_head_pipeline() {
    let answer = |diverged: u64, sha: &str, status: &str| {
        let job = json!([{"id": 90, "name": "test", "status": status}]);
        vec![
            detailed(&json!({
                "has_conflicts": null,
                "diverged_commits_count": diverged,
                "head_pipeline": {"id": 9, "sha": sha, "status": status}
            })),
            ok(&job),
            ok(&job),
        ]
    };
    let read = proved(
        Forge::GitLab,
        answer(0, H1, "success"),
        (&entry(H1), &base(&["pipeline"], true)),
    )
    .unwrap();
    assert!(read.up_to_date && read.whole);
    assert_eq!(read.mergeable, Some(true));
    assert_eq!(read.checks.len(), 1);
    assert_eq!(read.checks[0].state, CheckState::Passed);
    let stale = proved(
        Forge::GitLab,
        answer(2, H0, "failed"),
        (&entry(H1), &base(&[], true)),
    )
    .unwrap();
    assert!(!stale.up_to_date);
    assert_eq!(
        stale.checks,
        [Check {
            name: "test".to_owned(),
            state: CheckState::Failed,
        }],
        "a pipeline on another head counts for nothing, a status on this one for itself"
    );
    assert_eq!(read.clean, None);
    for conflicts in [true, false] {
        let answer = vec![
            detailed(&json!({
                "diverged_commits_count": 2,
                "has_conflicts": conflicts
            })),
            ok(&json!([])),
        ];
        let read = proved(Forge::GitLab, answer, (&entry(H1), &base(&[], true))).unwrap();
        assert_eq!(read.clean, Some(!conflicts));
    }
}

#[test]
fn a_commit_status_outside_the_head_pipeline_is_a_check_of_its_own() {
    let piped = detailed(&json!({
        "diverged_commits_count": 0,
        "head_pipeline": {"id": 9, "sha": H1, "status": "success"}
    }));
    let status = |id: u64, name: &str, (status, allowed): (&str, bool)| json!({"id": id, "name": name, "status": status, "allow_failure": allowed});
    let inside = status(90, "test", ("failed", true));
    let all = json!([
        inside.clone(),
        status(91, "ci/jenkins", ("failed", false)),
        status(92, "lint", ("failed", true)),
        status(93, "deploy", ("manual", true)),
        status(94, "gate", ("manual", false)),
        status(95, "scan", ("running", false)),
        { "name": "unnumbered", "status": "failed", "allow_failure": false },
    ]);
    let answers = vec![
        piped.clone(),
        ok(&all),
        ok(&json!([inside, { "name": "unnumbered", "status": "success" }])),
    ];
    let read = proved(Forge::GitLab, answers, (&entry(H1), &base(&[], true))).unwrap();
    let said: Vec<(&str, CheckState)> = read
        .checks
        .iter()
        .map(|check| (check.name.as_str(), check.state))
        .collect();
    assert_eq!(
        said,
        [
            ("pipeline", CheckState::Passed),
            ("ci/jenkins", CheckState::Failed),
            ("lint", CheckState::Passed),
            ("deploy", CheckState::Passed),
            ("gate", CheckState::Pending),
            ("scan", CheckState::Pending),
            ("unnumbered", CheckState::Failed),
        ]
    );
    assert!(read.whole);
    let full = pages(5, 100, |id| status(id as u64, "s", ("success", false)));
    let mut answers = vec![piped];
    answers.extend(full);
    answers.push(ok(&json!([])));
    let partial = proved(Forge::GitLab, answers, (&entry(H1), &base(&[], true))).unwrap();
    assert!(!partial.whole);
}

#[test]
fn pipelines_and_merge_states_map_to_herald_s() {
    use CheckState::{Failed, Passed, Pending};
    let piped: Vec<CheckState> = [
        "success", "skipped", "failed", "canceled", "running", "manual",
    ]
    .into_iter()
    .map(piped)
    .collect();
    assert_eq!(piped, [Passed, Passed, Failed, Failed, Pending, Pending]);
    assert_eq!(mergeable(Some("mergeable")), Some(true));
    for state in UNSETTLED {
        assert_eq!(mergeable(Some(state)), None, "{state}");
    }
    for state in [
        "conflict",
        "not_approved",
        "draft_status",
        "discussions_not_resolved",
    ] {
        assert_eq!(mergeable(Some(state)), Some(false), "{state}");
    }
    assert_eq!(mergeable(None), None);
}

#[test]
fn a_project_requiring_its_pipeline_requires_the_pipeline_check() {
    let read = branched(
        Forge::GitLab,
        vec![
            ok(&with(lab_project(), &json!({"visibility": "private", "merge_trains_enabled": true, "only_allow_merge_if_pipeline_succeeds": true}))),
            ok(&lab_branch(B1)),
        ],
    )
    .unwrap();
    assert_eq!(read.required, ["pipeline"]);
    assert_eq!(read.queue, Some(true));
    assert_eq!(read.head, B1);
    assert_eq!(read.visibility, herald_core::Visibility::Private);
    let bare = branched(Forge::GitLab, vec![ok(&lab_project()), ok(&lab_branch(B1))]).unwrap();
    assert_eq!(bare.required, Vec::<String>::new());
    assert_eq!(bare.queue, None);
}

#[test]
fn a_project_says_whether_its_trains_are_off_and_whether_it_merges_through_them_alone() {
    let read = |project: Value| {
        branched(
            Forge::GitLab,
            vec![ok(&with(lab_project(), &project)), ok(&lab_branch(B1))],
        )
        .unwrap()
        .queued
    };
    let off = read(json!({"visibility": "public", "merge_trains_enabled": false}));
    assert_eq!(off.unhanded.as_deref(), Some(TRAINS_OFF));
    assert!(!off.only);
    for (enforcement, only) in [
        ("enforce_for_all_users", true),
        ("enforce_with_owner_override", true),
        ("allow_bypass", false),
    ] {
        let on = json!({"visibility": "public", "merge_trains_enabled": true, "merge_train_enforcement": enforcement});
        assert_eq!(read(on).only, only, "{enforcement}");
        let trainless = json!({"visibility": "public", "merge_trains_enabled": false, "merge_train_enforcement": enforcement});
        assert!(!read(trainless).only, "{enforcement}");
    }
    let on = read(json!({"visibility": "public", "merge_trains_enabled": true}));
    assert_eq!(on, Queued::default());
}

#[test]
fn an_approval_counts_only_where_gitlab_noted_it_after_the_latest_push() {
    let note = |body: &str, minute: u32, system: bool| {
        with(noted(body, &stamp(minute)), &json!({ "system": system }))
    };
    let read = |notes: Value| {
        approved_by(
            Forge::GitLab,
            vec![
                ok(&json!([version(H2, 20), version(H1, 5)])),
                ok(&notes),
                ok(&member(30)),
            ],
            Permission::Write,
        )
        .unwrap()
    };
    let approved = "approved this merge request";
    assert_eq!(read(json!([note(approved, 30, true)])), (true, true));
    assert_eq!(read(json!([note(approved, 10, true)])), (false, true));
    assert_eq!(read(json!([note(approved, 20, true)])), (false, true));
    assert_eq!(read(json!([note(approved, 30, false)])), (false, true));
    let taken_back = json!([
        note(approved, 30, true),
        note("unapproved this merge request", 31, true)
    ]);
    assert_eq!(read(taken_back), (false, true));
    let other = json!([
        note(approved, 30, true),
        note("requested review from @r", 31, true)
    ]);
    assert_eq!(read(other), (true, true));
    let refused_versions = approved_by(Forge::GitLab, vec![refused(404)], Permission::Write);
    assert!(refused_versions.is_err());
}

#[test]
fn an_approval_noted_within_the_skew_after_the_latest_push_proves_nothing() {
    let read = |second: u32| {
        let note = json!([noted(
            "approved this merge request",
            &at_second(20, second).to_string()
        )]);
        approved_within(
            Forge::GitLab,
            vec![
                ok(&json!([version(H2, 20), version(H1, 5)])),
                ok(&note),
                ok(&member(30)),
            ],
            (Permission::Write, jiff::SignedDuration::from_secs(5)),
        )
        .unwrap()
    };
    assert_eq!(read(3), (false, true));
    assert_eq!(read(5), (false, true));
    assert_eq!(read(6), (true, true));
}

#[test]
fn a_label_removed_by_a_deleted_account_takes_it_out_and_other_actions_are_no_mark() {
    let read = |events: Value, answers: Vec<Response>| {
        let mut all = vec![ok(&merge(H1)), ok(&events), ok(&member(30))];
        all.extend(answers);
        entered(Forge::GitLab, all, &Enter::default()).unwrap()
    };
    let removed = json!([
        label_event("add", 2, 10),
        labelled("remove", &Value::Null, 12)
    ]);
    assert_eq!(read(removed, Vec::new()), []);
    let other = json!([label_event("add", 2, 10), label_event("move", 2, 12)]);
    let stands = read(other, vec![ok(&json!([version(H1, 1)]))]);
    assert_eq!(stands.len(), 1);
    assert_eq!(stands[0].gesture.at, at(10));
}

#[test]
fn a_command_comment_by_a_developer_queues_and_an_edited_one_does_not() {
    let note = |id: u64, minute: u32, updated: u32| {
        with(
            lab_note(&lab_user(&format!("u{id}"), id), "/merge", minute),
            &json!({ "updated_at": stamp(updated) }),
        )
    };
    let read = entered(
        Forge::GitLab,
        vec![
            ok(&merge(H1)),
            ok(&json!([
                note(3, 12, 13),
                note(2, 10, 10),
                lab_note(&Value::Null, "/merge", 11)
            ])),
            ok(&member(30)),
            ok(&json!([version(H1, 1)])),
        ],
        &Enter::Comment("/merge".to_owned()),
    )
    .unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].gesture.by, "u2");
    assert_eq!(read[0].gesture.at, at(10));
}

#[test]
fn one_gitlab_names_no_id_for_holds_no_role() {
    let http = herald_testing::ScriptedHttp::new(Vec::new());
    let nameless = Actor {
        login: String::new(),
        id: None,
    };
    let role = pollster::block_on(role(
        &super::super::tests::reader(Forge::GitLab),
        &http,
        &nameless,
    ));
    assert_eq!(role.unwrap(), herald_kinds::Holds::Unsaid);
}

#[test]
fn an_approved_queue_binds_an_approval_noted_within_the_skew_to_no_head() {
    let read = |second: u32| {
        let note = json!([noted(
            "approved this merge request",
            &at_second(20, second).to_string()
        )]);
        let versions = json!([version(H1, 5), version(H2, 20)]);
        entered_least(
            Forge::GitLab,
            vec![
                ok(&merge(H2)),
                ok(&json!([label_event("add", 2, 30)])),
                ok(&member(30)),
                ok(&versions),
                ok(&versions),
                ok(&note),
                ok(&member(30)),
            ],
            (
                &Enter::default(),
                Permission::Write,
                herald_core::merging::Vouches::Approved,
            ),
        )
        .unwrap()
    };
    assert!(!read(3)[0].approved);
    assert!(read(6)[0].approved);
}

/// `count` versions of a merge request, the newest first, `newest` at
/// minute 20 before the others.
fn many(count: usize, newest: &str) -> Vec<Response> {
    let size = 100;
    pages(count.div_ceil(size), size, |index| {
        if index == 0 {
            version(newest, 20)
        } else {
            version(&sha(index), 1)
        }
    })
}

#[test]
fn a_merge_request_with_more_versions_than_herald_reads_places_no_head_and_binds_no_approval() {
    let gestured = |versions: Vec<Response>| {
        let mut answers = vec![
            ok(&merge(H1)),
            ok(&json!([label_event("add", 2, 30)])),
            ok(&member(30)),
        ];
        answers.extend(versions);
        entered(Forge::GitLab, answers, &Enter::default()).unwrap()
    };
    let note = json!([noted("approved this merge request", &stamp(30))]);
    let approved = |versions: Vec<Response>| {
        let mut answers = versions;
        answers.extend([ok(&note), ok(&member(30))]);
        approved_by(Forge::GitLab, answers, Permission::Write).unwrap()
    };
    let end = ok(&json!([]));
    let mut whole = many(MOST_LISTED - 100, H2);
    whole.push(end);
    let placed = gestured(whole.clone());
    assert_eq!(placed[0].gesture.head.as_deref(), Some(H1));
    assert_eq!(placed[0].arrived, Some(at(20)));
    assert_eq!(approved(whole), (true, true));
    let cut = many(MOST_LISTED, H2);
    let unplaced = gestured(cut.clone());
    assert_eq!(unplaced[0].gesture.head, None);
    assert_eq!(unplaced[0].arrived, None);
    assert_eq!(approved(cut), (false, true));
}

#[test]
fn a_version_gitlab_names_no_head_of_leaves_the_next_push_s_unknown() {
    let headless = with(version(H1, 5), &json!({ "head_commit_sha": null }));
    let read = entered(
        Forge::GitLab,
        vec![
            ok(&merge(H2)),
            ok(&json!([label_event("add", 2, 10)])),
            ok(&member(30)),
            ok(&json!([version(H2, 20), headless, version(H1, 1)])),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(read[0].gesture.head, None);
}

#[test]
fn statuses_gitlab_shows_none_of_are_refused() {
    let refused = vec![detailed(&json!({})), refused(404)];
    let read = proved(Forge::GitLab, refused, (&entry(H1), &base(&[], true)));
    let why = read.unwrap_err().into_reason();
    assert!(
        why.starts_with("the forge refused the head's commit statuses"),
        "{why}"
    );
}

#[test]
fn a_chat_gesture_s_maker_is_found_by_their_username_and_their_role_read_by_their_id() {
    let chat = std::collections::BTreeMap::from([(7, vec![chat_mark(70, "Dev", (10, true))])]);
    let (http, read) = entered_chat(
        Forge::GitLab,
        vec![
            ok(&merge(H2)),
            ok(&json!([lab_user("other", 9), lab_user("dev", 2)])),
            ok(&member(30)),
            ok(&json!([version(H2, 5)])),
        ],
        &chat,
    );
    let read = read.unwrap();
    assert_eq!(read[0].gesture.role, Some(Permission::Write));
    let urls: Vec<String> = http
        .requests()
        .iter()
        .map(|request| request.url.expose().to_string())
        .collect();
    assert!(urls[1].ends_with("/users?username=Dev"), "{urls:?}");
    assert!(urls[2].ends_with("/members/all/2"), "{urls:?}");
    let (_, unknown) = entered_chat(
        Forge::GitLab,
        vec![ok(&merge(H2)), ok(&json!([])), refused(404)],
        &chat,
    );
    assert_eq!(unknown.unwrap(), []);
    let (_, gone) = entered_chat(Forge::GitLab, vec![ok(&merge(H2)), refused(404)], &chat);
    assert_eq!(gone.unwrap(), []);
}
