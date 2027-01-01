use herald_core::merging::{Check, CheckState, SKEW};
use herald_core::{BumpSize, Permission};
use herald_testing::ScriptedHttp;
use lunarlight_http::Response;
use serde_json::{Value, json};

use super::super::tests::whole::{
    B1, H1, H2, H6, H7, hub_branch, hub_commit, hub_label, hub_pull, hub_repository, hub_review,
    hub_user, lab_branch, lab_merge, lab_project, lab_user, with,
};
use super::super::tests::{at, ok, pages, reader, refused, stamp};
use super::*;

/// Every costly fact a rule reads.
const EVERY: Needs = Needs {
    paths: true,
    checks: true,
    bumps: true,
    approved: true,
    arrived: true,
};

/// What `forge` reads of the pull requests into `main` that `needs` and
/// `number` ask, answering with `answers`.
fn read(
    forge: Forge,
    answers: Vec<Response>,
    (needs, number): (Needs, Option<u64>),
) -> (ScriptedHttp, Result<Vec<Candidate>, Unpolled>) {
    let http = ScriptedHttp::new(answers);
    let asked = RuleAsked {
        needs,
        least: Permission::Write,
        skew: SKEW,
        number,
    };
    let read = pollster::block_on(reader(forge).candidates_of(&http, "main", asked));
    (http, read)
}

/// A bump of `package` by `size`.
fn bumped(package: &str, size: Option<BumpSize>) -> Bumped {
    Bumped {
        package: package.to_owned(),
        size,
    }
}

/// A head commit's message carrying Dependabot's metadata of a bump of
/// `serde` by `size`.
fn metadata(size: &str) -> String {
    format!(
        "Bump the cargo group with 1 update\n\n---\nupdated-dependencies:\n- dependency-name: serde\n  dependency-type: direct:production\n  update-type: version-update:semver-{size}\n...\n"
    )
}

/// A GitHub pull request `number` on `head`, titled `title`, opened by
/// `user` from `repo`.
fn github_pull(number: u64, (head, title): (&str, &str), user: &Value, repo: &Value) -> Value {
    with(
        hub_pull(number, head),
        &json!({
            "title": title, "user": user,
            "head": { "sha": head, "ref": "deps", "repo": repo },
            "labels": [hub_label("dependencies")]
        }),
    )
}

/// The repository named `full_name`, as a pull request's head names it.
fn repository(full_name: &str) -> Value {
    json!({ "id": 9, "full_name": full_name })
}

#[test]
fn one_github_pull_request_is_read_with_every_costly_fact_a_rule_asks() {
    let pull = github_pull(
        7,
        (H7, "chore: update dependency serde to 1.0.2"),
        &json!({ "login": "dependabot[bot]", "id": 9, "type": "Bot" }),
        &repository("O/R"),
    );
    let answers = vec![
        ok(&pull),
        ok(&hub_repository()),
        ok(&json!([])),
        ok(&with(
            hub_branch(B1),
            &json!({ "protected": true, "protection": {
                "required_status_checks": { "contexts": ["test"], "checks": [] }
            }}),
        )),
        ok(&json!([])),
        ok(&hub_commit(H7, &metadata("minor"))),
        ok(&json!([
            { "sha": "f1", "filename": "Cargo.toml", "status": "modified" },
            { "sha": "f2", "filename": "Cargo.lock", "status": "renamed", "previous_filename": "old/Cargo.lock" }
        ])),
        ok(&json!([hub_review(&hub_user("r", 3), "APPROVED", H7)])),
        ok(
            &json!({ "permission": "write", "role_name": "write", "user": with(hub_user("r", 3), &json!({ "permissions": { "pull": true, "push": true } })) }),
        ),
        ok(&json!([{ "before": H6, "after": H7, "timestamp": stamp(5), "activity_type": "push" }])),
        ok(&json!({ "status": "ahead", "ahead_by": 1, "behind_by": 0, "commits": [] })),
        ok(&with(pull, &json!({ "mergeable_state": "clean" }))),
        ok(&json!({ "total_count": 1, "check_runs": [
            { "id": 1, "name": "test", "status": "completed", "conclusion": "success" }
        ]})),
        ok(&json!({ "total_count": 0, "statuses": [] })),
    ];
    let (http, read) = read(Forge::GitHub, answers, (EVERY, Some(7)));
    let candidates = read.unwrap();
    let [candidate] = &candidates[..] else {
        panic!("one pull request");
    };
    assert_eq!((candidate.number, candidate.head.as_str()), (7, H7));
    assert_eq!(
        candidate.facts,
        Facts {
            author: Some("dependabot[bot]".to_owned()),
            bot: Some(true),
            fork: Some(false),
            labels: vec!["dependencies".to_owned()],
            bumps: Some(vec![bumped("serde", Some(BumpSize::Minor))]),
            paths: Some(vec![
                "Cargo.lock".to_owned(),
                "Cargo.toml".to_owned(),
                "old/Cargo.lock".to_owned()
            ]),
            green: None,
            approved: Some(true),
            arrived: Some(at(5)),
        }
    );
    let proved = candidate.proved.as_ref().unwrap();
    assert!(proved.whole && proved.up_to_date);
    assert_eq!(
        proved.checks,
        [Check {
            name: "test".to_owned(),
            state: CheckState::Passed,
        }]
    );
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(asked.len(), 14);
    assert!(
        asked[5].ends_with(&format!("/repos/o/r/commits/{H7}")),
        "{asked:?}"
    );
    assert!(
        asked[9].contains("/repos/O/R/activity?ref=refs%2Fheads%2Fdeps&direction=desc"),
        "{asked:?}"
    );
}

#[test]
fn a_github_listing_gives_the_bump_its_title_sizes_and_reads_the_message_of_one_it_does_not() {
    let listing = json!([
        github_pull(
            1,
            (H1, "Bump serde from 1.0.1 to 1.0.2"),
            &json!({ "login": "someone", "id": 1, "type": "User" }),
            &repository("fork/r"),
        ),
        github_pull(2, (H2, ""), &Value::Null, &Value::Null),
    ]);
    let bumps = Needs {
        bumps: true,
        ..Needs::default()
    };
    let answers = vec![ok(&listing), ok(&hub_commit(H2, "tidy"))];
    let (http, read) = read(Forge::GitHub, answers, (bumps, None));
    let read = read.unwrap();
    let facts: Vec<_> = read
        .iter()
        .map(|candidate| {
            let facts = &candidate.facts;
            (
                facts.bumps.clone(),
                facts.fork,
                facts.bot,
                facts.author.clone(),
            )
        })
        .collect();
    assert_eq!(
        facts,
        [
            (
                Some(vec![bumped("serde", Some(BumpSize::Patch))]),
                Some(true),
                Some(false),
                Some("someone".to_owned())
            ),
            (None, Some(true), None, None)
        ]
    );
    assert!(read.iter().all(|candidate| candidate.proved.is_none()));
    assert_eq!(http.asked().len(), 2);
}

#[test]
fn more_open_pull_requests_than_herald_reads_whole_are_refused_only_where_a_costly_fact_is_asked() {
    let many: Vec<Value> = (1..=u64::try_from(MOST_ENTERED).unwrap() + 1)
        .map(|number| {
            github_pull(
                number,
                (&format!("h{number}"), ""),
                &Value::Null,
                &Value::Null,
            )
        })
        .collect();
    let listing = ok(&Value::Array(many));
    let costly = Needs {
        paths: true,
        ..Needs::default()
    };
    let (_, refused) = read(Forge::GitHub, vec![listing.clone()], (costly, None));
    let why = refused.unwrap_err().into_reason();
    assert!(
        why.starts_with(&format!(
            "more than {MOST_ENTERED} open pull requests into the branch"
        )),
        "{why}"
    );
    let (_, cheap) = read(Forge::GitHub, vec![listing], (Needs::default(), None));
    assert_eq!(cheap.unwrap().len(), MOST_ENTERED + 1);
}

#[test]
fn as_many_open_pull_requests_as_herald_reads_whole_are_read_for_a_costly_fact() {
    let most: Vec<Value> = (1..=u64::try_from(MOST_ENTERED).unwrap())
        .map(|number| {
            github_pull(
                number,
                (&format!("h{number}"), "Bump serde from 1.0.1 to 1.0.2"),
                &Value::Null,
                &Value::Null,
            )
        })
        .collect();
    let bumps = Needs {
        bumps: true,
        ..Needs::default()
    };
    let (http, read) = read(Forge::GitHub, vec![ok(&Value::Array(most))], (bumps, None));
    assert_eq!(read.unwrap().len(), MOST_ENTERED);
    assert_eq!(http.asked().len(), 1);
}

#[test]
fn a_gitlab_merge_request_is_read_with_its_message_diffs_and_pipeline() {
    let merge = with(
        lab_merge(1, H1),
        &json!({
            "title": "update dependency serde to 2", "labels": ["dependencies"],
            "author": lab_user("renovate-bot", 4),
            "source_project_id": 2, "source_branch": "renovate/serde"
        }),
    );
    let job = json!([{ "id": 90, "name": "test", "status": "success" }]);
    let answers = vec![
        ok(&json!([merge])),
        ok(&lab_project()),
        ok(&lab_branch(B1)),
        ok(&json!({ "id": H1, "message": "Update dependency serde to 2", "parent_ids": [B1] })),
        ok(&json!([{ "new_path": "Cargo.toml", "old_path": "Cargo.toml" }])),
        ok(&json!({ "changes_count": "1" })),
        ok(&with(
            merge,
            &json!({
                "diverged_commits_count": 0,
                "head_pipeline": { "id": 9, "sha": H1, "status": "success" }
            }),
        )),
        ok(&job),
        ok(&job),
    ];
    let needs = Needs {
        paths: true,
        checks: true,
        bumps: true,
        ..Needs::default()
    };
    let (http, read) = read(Forge::GitLab, answers, (needs, None));
    let candidates = read.unwrap();
    let [candidate] = &candidates[..] else {
        panic!("one merge request");
    };
    assert_eq!(candidate.facts.fork, Some(true));
    assert_eq!(candidate.facts.bot, None);
    assert_eq!(candidate.facts.bumps, Some(vec![bumped("serde", None)]));
    assert_eq!(candidate.facts.paths, Some(vec!["Cargo.toml".to_owned()]));
    assert!(
        candidate
            .proved
            .as_ref()
            .is_some_and(|proved| proved.up_to_date)
    );
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert!(
        asked[3].ends_with(&format!("/repository/commits/{H1}")),
        "{asked:?}"
    );
    assert!(asked[4].contains("/merge_requests/1/diffs?"), "{asked:?}");
}

#[test]
fn a_forgejo_pull_request_is_read_with_its_commit_s_message_and_statuses() {
    let pull = with(
        hub_pull(1, H1),
        &json!({ "user": hub_user("bump[bot]", 4) }),
    );
    let answers = vec![
        ok(&json!([pull])),
        ok(&json!([])),
        ok(&hub_repository()),
        ok(&lab_branch(B1)),
        ok(&hub_commit(H1, &metadata("patch"))),
        ok(&with(pull, &json!({ "merge_base": B1, "mergeable": true }))),
        ok(&json!({ "total_count": 0, "statuses": [] })),
    ];
    let needs = Needs {
        checks: true,
        bumps: true,
        ..Needs::default()
    };
    let (http, read) = read(Forge::Forgejo, answers, (needs, None));
    let candidates = read.unwrap();
    let [candidate] = &candidates[..] else {
        panic!("one pull request");
    };
    assert_eq!(candidate.facts.fork, Some(false));
    assert_eq!(candidate.facts.bot, None);
    assert_eq!(
        candidate.facts.bumps,
        Some(vec![bumped("serde", Some(BumpSize::Patch))])
    );
    assert!(candidate.proved.as_ref().is_some_and(|proved| proved.whole));
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert!(
        asked[4].ends_with(&format!("/repos/o/r/git/commits/{H1}")),
        "{asked:?}"
    );
}

#[test]
fn a_merge_request_whose_projects_gitlab_does_not_name_is_counted_as_a_fork_s() {
    let unnamed = with(lab_merge(1, H1), &json!({ "source_project_id": null }));
    let answers = vec![ok(&json!([unnamed, lab_merge(2, H2)]))];
    let (_, read) = read(Forge::GitLab, answers, (Needs::default(), None));
    let forks: Vec<Option<bool>> = read
        .unwrap()
        .into_iter()
        .map(|candidate| candidate.facts.fork)
        .collect();
    assert_eq!(forks, [Some(true), Some(false)]);
}

#[test]
fn a_pull_request_that_changes_more_files_than_herald_reads_names_none_of_them() {
    let paths = Needs {
        paths: true,
        ..Needs::default()
    };
    let file = |index| json!({ "filename": format!("f{index}"), "status": "added" });
    let changed = |files: Vec<Response>| {
        let mut answers = vec![ok(&hub_pull(7, H7))];
        answers.extend(files);
        let (_, read) = read(Forge::GitHub, answers, (paths, Some(7)));
        read.unwrap().remove(0).facts.paths
    };
    let mut whole = pages(1, 100, file);
    whole.push(ok(&json!([])));
    assert_eq!(changed(whole).map(|paths| paths.len()), Some(100));
    assert_eq!(changed(pages(5, 100, file)), None);
}

#[test]
fn a_merge_request_s_files_are_named_only_where_gitlab_counts_no_more_of_them() {
    let paths = Needs {
        paths: true,
        ..Needs::default()
    };
    let changed = |counted: Response| {
        let listed = json!([
            { "new_path": "a", "old_path": "a" }, { "new_path": "b", "old_path": "b" }
        ]);
        let answers = vec![ok(&lab_merge(1, H1)), ok(&listed), counted];
        let (http, read) = read(Forge::GitLab, answers, (paths, Some(1)));
        assert!(http.asked()[2].0.ends_with("/merge_requests/1"));
        read.unwrap().remove(0).facts.paths
    };
    let count = |count: &Value| changed(ok(&json!({ "changes_count": count })));
    assert_eq!(
        count(&json!("2")),
        Some(vec!["a".to_owned(), "b".to_owned()])
    );
    for cut in [json!("3"), json!("1000+"), json!(""), Value::Null] {
        assert_eq!(count(&cut), None, "{cut}");
    }
    assert_eq!(changed(refused(404)), None);
}
