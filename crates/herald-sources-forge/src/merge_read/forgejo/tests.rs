use herald_core::Permission;
use herald_core::merging::{Check, CheckState, Enter};
use lunarlight_http::Response;
use serde_json::{Value, json};

use super::super::tests::whole::{
    B1, H0, H1, H2, H3, H9, hub_comment, hub_label, hub_pull, hub_repository, hub_review, hub_user,
    lab_branch, with,
};
use super::super::tests::{
    LABEL, approved_by, at, base, branched, entered, entry, ok, pages, proved, refused, stamp,
};
use crate::Forge;

fn pulls(head: &str) -> Value {
    let labels = json!([hub_label(LABEL)]);
    json!([
        with(
            hub_pull(3, H3),
            &json!({ "base": { "ref": "dev", "sha": B1 }, "labels": labels }),
        ),
        with(hub_pull(4, head), &json!({ "labels": labels })),
    ])
}

/// The timeline entry of the kind `kind` at `minute`, as Forgejo lists one.
fn timed(kind: &str, login: &str, minute: u32) -> Value {
    json!({ "id": minute, "type": kind, "user": hub_user(login, 2), "created_at": stamp(minute), "updated_at": stamp(minute), "body": "", "label": null })
}

fn labelled(body: &str, login: &str, minute: u32) -> Value {
    with(
        timed("label", login, minute),
        &json!({ "body": body, "label": hub_label(LABEL) }),
    )
}

fn push(force: bool, ids: &[&str], minute: u32) -> Value {
    let body = json!({"is_force_push": force, "commit_ids": ids}).to_string();
    with(
        timed("pull_push", "author", minute),
        &json!({ "body": body }),
    )
}

/// What Forgejo says of the role `role`.
fn permitted(role: &str) -> Response {
    ok(&json!({ "permission": role, "role_name": role, "user": hub_user("w", 2) }))
}

#[test]
fn a_label_a_writer_added_stands_where_no_push_came_after_it() {
    let timeline = json!([push(false, &[H1], 5), labelled("1", "w", 10)]);
    let read = entered(
        Forge::Forgejo,
        vec![
            ok(&pulls(H1)),
            ok(&json!([])),
            ok(&timeline),
            ok(&json!([])),
            permitted("write"),
            ok(&timeline),
            ok(&json!([])),
        ],
        &Enter::default(),
    )
    .unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].number, 4);
    assert_eq!(read[0].gesture.head.as_deref(), Some(H1));
    assert_eq!(read[0].gesture.role, Some(Permission::Write));
    assert_eq!(read[0].arrived, Some(at(5)));
    assert!(read[0].whole);
}

#[test]
fn a_push_after_the_label_vouches_only_for_the_head_a_forced_one_moved_from() {
    let read = |push: Value| {
        let timeline = json!([labelled("1", "w", 10), push]);
        entered(
            Forge::Forgejo,
            vec![
                ok(&pulls(H2)),
                ok(&json!([])),
                ok(&timeline),
                ok(&json!([])),
                permitted("write"),
                ok(&timeline),
                ok(&json!([])),
            ],
            &Enter::default(),
        )
        .unwrap()
        .remove(0)
        .gesture
        .head
    };
    assert_eq!(read(push(true, &[H1, H2], 20)).as_deref(), Some(H1));
    assert_eq!(read(push(false, &[H2], 20)), None);
}

#[test]
fn a_label_removed_past_the_timeline_herald_reads_is_never_read_as_standing() {
    let mut answers = vec![ok(&pulls(H1)), ok(&json!([]))];
    let item = |index: usize| {
        if index == 0 {
            labelled("1", "w", 10)
        } else {
            timed("comment", "c", 11)
        }
    };
    answers.extend(pages(10, 50, item));
    answers.push(permitted("admin"));
    answers.extend(pages(10, 50, item));
    let read = entered(Forge::Forgejo, answers, &Enter::default()).unwrap();
    assert_eq!(read.len(), 1);
    assert!(!read[0].whole);
}

#[test]
fn a_role_forgejo_refuses_to_say_stops_the_read() {
    let error = entered(
        Forge::Forgejo,
        vec![
            ok(&pulls(H1)),
            ok(&json!([])),
            ok(&json!([labelled("1", "w", 10)])),
            ok(&json!([])),
            refused(403),
        ],
        &Enter::default(),
    )
    .unwrap_err();
    assert!(error.into_reason().contains("administers the repository"));
}

#[test]
fn a_pull_request_is_proved_from_its_merge_base_and_head_statuses() {
    let answers = |total: usize| {
        vec![
            ok(&with(
                hub_pull(1, H1),
                &json!({"merge_base": B1, "mergeable": true}),
            )),
            ok(&json!({"total_count": total, "statuses": [
                {"id": 1, "context": "ci/test", "status": "success"},
                {"id": 1, "context": "ci/lint", "status": "pending"},
                {"id": 1, "context": "deploy", "status": "warning"}
            ]})),
            ok(&json!({"total_count": total, "statuses": null})),
        ]
    };
    let read = proved(
        Forge::Forgejo,
        answers(3),
        (&entry(H1), &base(&["ci/*", "docs"], true)),
    )
    .unwrap();
    assert!(read.up_to_date && read.whole);
    assert_eq!((read.mergeable, read.clean), (Some(true), Some(true)));
    let mut conflicting = answers(3);
    conflicting[0] = ok(&with(
        hub_pull(1, H1),
        &json!({"merge_base": B1, "mergeable": false}),
    ));
    let read_conflicting =
        proved(Forge::Forgejo, conflicting, (&entry(H1), &base(&[], true))).unwrap();
    assert_eq!(read_conflicting.clean, Some(false));
    assert_eq!(read.required, ["ci/lint", "ci/test", "docs"]);
    let named = |name: &str, state| Check {
        name: name.to_owned(),
        state,
    };
    assert_eq!(
        read.checks,
        [
            named("ci/test", CheckState::Passed),
            named("ci/lint", CheckState::Pending),
            named("deploy", CheckState::Failed)
        ]
    );
    let partial = proved(Forge::Forgejo, answers(4), (&entry(H1), &base(&[], true))).unwrap();
    assert!(!partial.whole);
    let unglobbed = proved(
        Forge::Forgejo,
        answers(3),
        (&entry(H1), &base(&["ci/["], true)),
    )
    .unwrap();
    assert_eq!(unglobbed.required, ["ci/["]);
}

#[test]
fn a_branch_s_protection_names_its_required_status_checks() {
    let answers = |enabled: bool| {
        vec![
            ok(&with(hub_repository(), &json!({"internal": false}))),
            ok(&with(
                lab_branch(B1),
                &json!({"enable_status_check": enabled, "status_check_contexts": ["ci/*"]}),
            )),
        ]
    };
    let read = branched(Forge::Forgejo, answers(true)).unwrap();
    assert_eq!(read.required, ["ci/*"]);
    assert_eq!(read.queue, Some(false));
    assert_eq!(read.visibility, herald_core::Visibility::Public);
    let bare = branched(Forge::Forgejo, answers(false)).unwrap();
    assert_eq!(bare.required, Vec::<String>::new());
}

#[test]
fn a_writer_s_approval_of_the_head_approves_it_unless_dismissed() {
    let reviewed = |state: &str, dismissed: bool| {
        with(
            hub_review(&hub_user("r", 3), state, H2),
            &json!({ "dismissed": dismissed }),
        )
    };
    let read = |reviews: Value| {
        approved_by(
            Forge::Forgejo,
            vec![ok(&reviews), ok(&json!([])), permitted("write")],
            Permission::Write,
        )
        .unwrap()
    };
    assert_eq!(read(json!([reviewed("APPROVED", false)])), (true, true));
    assert_eq!(read(json!([reviewed("APPROVED", true)])), (false, true));
    let later = json!([
        reviewed("APPROVED", false),
        reviewed("REQUEST_CHANGES", false)
    ]);
    assert_eq!(read(later), (false, true));
    let neutral = json!([
        reviewed("APPROVED", false),
        reviewed("REQUEST_REVIEW", false)
    ]);
    assert_eq!(read(neutral), (true, true));
}

#[test]
fn a_command_comment_by_a_writer_queues_and_an_edited_or_nameless_one_does_not() {
    let comment = |user: &Value, minute: u32, updated: u32| {
        with(
            hub_comment(user, "/merge", minute),
            &json!({ "updated_at": stamp(updated) }),
        )
    };
    let comments = json!([
        comment(&hub_user("w", 2), 10, 10),
        comment(&Value::Null, 11, 11),
        comment(&hub_user("x", 3), 12, 13)
    ]);
    let read = entered(
        Forge::Forgejo,
        vec![
            ok(&pulls(H1)),
            ok(&json!([])),
            ok(&comments),
            permitted("write"),
            ok(&json!([push(false, &[H1], 5)])),
            ok(&json!([])),
        ],
        &Enter::Comment("/merge".to_owned()),
    )
    .unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].gesture.by, "w");
    assert_eq!(read[0].gesture.at, at(10));
    assert_eq!(read[0].gesture.head.as_deref(), Some(H1));
}

#[test]
fn a_timeline_cut_before_its_newest_entries_places_no_head() {
    let item = |index: usize| match index {
        0 => push(true, &[H0, H1], 5),
        1 => labelled("1", "w", 10),
        _ => timed("comment", "c", 11),
    };
    let mut answers = vec![ok(&pulls(H9)), ok(&json!([]))];
    answers.extend(pages(10, 50, item));
    answers.push(permitted("write"));
    answers.extend(pages(10, 50, item));
    let read = entered(Forge::Forgejo, answers, &Enter::default()).unwrap();
    assert_eq!(read[0].gesture.head, None);
    assert_eq!(read[0].arrived, None);
    assert!(!read[0].whole);
}

#[test]
fn a_branch_forgejo_names_no_head_of_is_refused() {
    let headless = with(lab_branch(B1), &json!({ "commit": null }));
    let read = branched(Forge::Forgejo, vec![ok(&hub_repository()), ok(&headless)]);
    assert_eq!(
        read.unwrap_err().into_reason(),
        "the forge found no head of the branch"
    );
}
