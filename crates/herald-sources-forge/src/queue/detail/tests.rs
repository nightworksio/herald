use herald_core::Review;
use lunarlight_forge::{List, Repository};
use lunarlight_http::{Headers, Response};
use serde_json::{Value, json};

use super::{CHECKS, Changed, Checks, FILES, PAGE, REVIEWS, runs, runs_path};
use crate::{Forge, Origin, SourceOptions};

fn repository(forge: Forge) -> Repository {
    Origin::new(forge, &SourceOptions::default(), "o/r")
        .paged(None, PAGE)
        .unwrap()
}

fn answer(body: &Value, headers: &[(&str, &str)]) -> Response {
    Response::new(
        200,
        Headers::received(headers.iter().copied()),
        body.to_string().into_bytes(),
    )
}

/// What `list` lists in `answer`.
fn listed<T>(
    what: &'static str,
    mut list: List<T>,
    answer: Response,
) -> lunarlight_forge::Listed<T> {
    match crate::asked::paged(what, &mut list, answer) {
        Ok(listed) => listed,
        Err(unasked) => panic!("{:?}", herald_kinds::Unpolled::from(unasked)),
    }
}

fn on(forge: Forge, body: &Value, requested: bool) -> Review {
    let mut given = body.clone();
    for (id, review) in given.as_array_mut().unwrap().iter_mut().enumerate() {
        review["id"] = json!(id);
    }
    let list = repository(forge).reviews(7).unwrap();
    let given = listed(REVIEWS, list, answer(&given, &[]));
    super::reviews(forge, given.items(), requested)
}

fn review(body: &Value, requested: bool) -> Review {
    on(Forge::GitHub, body, requested)
}

fn given(login: &str, state: &str) -> Value {
    json!({ "user": { "login": login }, "state": state, "author_association": "MEMBER" })
}

fn by(association: &str, state: &str) -> Value {
    json!({ "user": { "login": "eve" }, "state": state, "author_association": association })
}

#[test]
fn each_reviewer_s_last_verdict_stands_and_a_change_asked_outweighs_an_approval() {
    assert_eq!(review(&json!([]), false), Review::Unasked);
    assert_eq!(review(&json!([]), true), Review::Requested);
    assert_eq!(
        review(&json!([given("ann", "APPROVED")]), true),
        Review::Approved
    );
    assert_eq!(
        review(
            &json!([given("ann", "APPROVED"), given("bob", "CHANGES_REQUESTED")]),
            false
        ),
        Review::ChangesRequested
    );
    assert_eq!(
        review(&json!([given("ann", "REQUEST_CHANGES")]), false),
        Review::ChangesRequested
    );
    assert_eq!(
        review(
            &json!([given("ann", "CHANGES_REQUESTED"), given("ann", "APPROVED")]),
            false
        ),
        Review::Approved
    );
    assert_eq!(
        review(
            &json!([given("ann", "APPROVED"), given("ann", "COMMENTED")]),
            false
        ),
        Review::Approved
    );
}

#[test]
fn a_dismissed_review_or_one_by_nobody_says_nothing() {
    assert_eq!(
        review(
            &json!([given("ann", "APPROVED"), given("ann", "DISMISSED")]),
            true
        ),
        Review::Requested
    );
    assert_eq!(
        on(
            Forge::Forgejo,
            &json!([ { "user": { "login": "ann" }, "state": "APPROVED", "dismissed": true } ]),
            false
        ),
        Review::Unasked
    );
    assert_eq!(
        review(&json!([ { "user": null, "state": "APPROVED" } ]), false),
        Review::Unasked
    );
}

#[test]
fn only_a_trusted_reviewer_s_verdict_decides_on_github() {
    for association in ["OWNER", "MEMBER", "COLLABORATOR"] {
        assert_eq!(
            review(&json!([by(association, "APPROVED")]), false),
            Review::Approved
        );
    }
    for association in ["CONTRIBUTOR", "FIRST_TIME_CONTRIBUTOR", "NONE"] {
        assert_eq!(
            review(&json!([by(association, "APPROVED")]), true),
            Review::Requested
        );
        assert_eq!(
            review(&json!([by(association, "CHANGES_REQUESTED")]), false),
            Review::Unasked
        );
    }
    assert_eq!(
        review(
            &json!([given("ann", "APPROVED"), by("NONE", "CHANGES_REQUESTED")]),
            false
        ),
        Review::Approved
    );
}

#[test]
fn only_an_official_review_decides_on_forgejo() {
    let official = |official: bool| json!([ { "user": { "login": "ann" }, "state": "APPROVED", "official": official } ]);
    assert_eq!(on(Forge::Forgejo, &official(true), false), Review::Approved);
    assert_eq!(on(Forge::Forgejo, &official(false), false), Review::Unasked);
}

#[test]
fn a_verdict_whose_reviewer_s_standing_is_unread_leaves_the_review_unknown() {
    let bare = json!([ { "user": { "login": "ann" }, "state": "APPROVED" } ]);
    assert_eq!(review(&bare, false), Review::Unknown);
    assert_eq!(on(Forge::Forgejo, &bare, false), Review::Unknown);
    let comment = json!([ { "user": { "login": "ann" }, "state": "COMMENTED" } ]);
    assert_eq!(review(&comment, true), Review::Requested);
    let dismissed =
        json!([given("ann", "APPROVED"), { "user": { "login": "ann" }, "state": "DISMISSED" }]);
    assert_eq!(review(&dismissed, false), Review::Unasked);
}

fn github(listed: &Value) -> Checks {
    let body = json!({ "check_runs": listed }).to_string();
    runs(body.as_bytes(), 1 << 20).unwrap()
}

fn run(name: &str, status: &str, conclusion: Option<&str>) -> Value {
    json!({ "name": name, "status": status, "conclusion": conclusion })
}

#[test]
fn github_s_check_runs_tell_the_checks_naming_each_that_failed() {
    assert_eq!(github(&json!([])), Checks::Absent);
    assert_eq!(runs(b"{}", 1 << 20).unwrap(), Checks::Absent);
    assert_eq!(
        github(&json!([run("test", "completed", Some("success"))])),
        Checks::Passed
    );
    assert_eq!(
        github(&json!([
            run("test", "completed", Some("success")),
            run("lint", "in_progress", None)
        ])),
        Checks::Pending
    );
    assert_eq!(
        github(&json!([
            run("test", "completed", Some("timed_out")),
            run("lint", "queued", None),
            run("doc", "completed", Some("neutral"))
        ])),
        Checks::Failed(vec!["test".to_owned()])
    );
}

fn forgejo(statuses: &Value) -> Checks {
    let http = herald_testing::ScriptedHttp::new(vec![answer(
        &json!({ "state": "ignored", "statuses": statuses }),
        &[],
    )]);
    let asked = repository(Forge::Forgejo).checks("abc");
    let found = pollster::block_on(crate::asked::found(&http, CHECKS, asked));
    let Ok(found) = found else {
        panic!("the statuses read");
    };
    super::statuses(found.items())
}

fn status(context: &str, state: &str) -> Value {
    json!({ "context": context, "status": state })
}

#[test]
fn forgejo_s_combined_status_tells_the_checks_naming_each_that_failed() {
    assert_eq!(forgejo(&json!([])), Checks::Absent);
    assert_eq!(
        forgejo(&json!([status("ci", "success"), status("lint", "warning")])),
        Checks::Passed
    );
    assert_eq!(
        forgejo(&json!([status("ci", "success"), status("lint", "pending")])),
        Checks::Pending
    );
    assert_eq!(
        forgejo(&json!([status("ci", "failure"), status("lint", "error")])),
        Checks::Failed(vec!["ci".to_owned(), "lint".to_owned()])
    );
}

#[test]
fn github_s_check_runs_are_asked_by_their_path_and_read_within_their_size() {
    assert_eq!(runs_path("abc"), "/commits/abc/check-runs?per_page=100");
    assert!(matches!(
        runs(b"{}", 1),
        Err(herald_wire::SourceError::TooLarge {
            what: CHECKS,
            limit: 1
        })
    ));
}

fn files(forge: Forge, body: &Value, headers: &[(&str, &str)]) -> Changed {
    let list = repository(forge).changed_files(4).unwrap();
    super::changed(&listed(FILES, list, answer(body, headers)))
}

fn paths(changed: &Changed) -> Vec<&str> {
    changed.paths.iter().map(String::as_str).collect()
}

#[test]
fn a_pull_request_s_changed_paths_are_read_with_each_path_it_changes_from() {
    let read = files(
        Forge::GitHub,
        &json!([
            { "filename": "src/new.rs", "previous_filename": "src/old.rs", "status": "renamed" },
            { "filename": "README.md", "status": "modified" }
        ]),
        &[],
    );
    assert_eq!(paths(&read), ["README.md", "src/new.rs", "src/old.rs"]);
    assert!(read.whole);
    let read = files(
        Forge::GitLab,
        &json!([
            { "new_path": "docs/a.md", "old_path": "docs/a.md" },
            { "new_path": "b.md", "old_path": "a.md", "renamed_file": true }
        ]),
        &[],
    );
    assert_eq!(paths(&read), ["a.md", "b.md", "docs/a.md"]);
}

#[test]
fn a_full_page_or_one_the_forge_counts_more_than_is_not_every_path() {
    let page = |count: usize| {
        let files: Vec<Value> = (0..count)
            .map(|place| json!({ "filename": format!("f{place}"), "status": "added" }))
            .collect();
        Value::from(files)
    };
    assert!(files(Forge::GitHub, &page(PAGE - 1), &[]).whole);
    assert!(!files(Forge::GitHub, &page(PAGE), &[]).whole);
    for (total, whole) in [("49", true), ("50", true), ("51", false)] {
        let read = files(Forge::Forgejo, &page(50), &[("X-Total-Count", total)]);
        assert_eq!(read.whole, whole, "{total}");
        assert_eq!(read.paths.len(), 50);
    }
}
