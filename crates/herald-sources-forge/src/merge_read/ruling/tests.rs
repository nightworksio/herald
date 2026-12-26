use herald_core::merging::{Check, CheckState, SKEW};
use herald_core::{BumpSize, Permission};
use herald_testing::ScriptedHttp;
use lunarlight_http::Response;
use serde_json::{Value, json};

use super::super::tests::{at, ok, reader, stamp};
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
    json!({
        "number": number, "html_url": format!("https://github.com/o/r/pull/{number}"),
        "node_id": format!("PR_{number}"), "state": "open", "draft": false,
        "base": { "ref": "main" }, "title": title, "user": user,
        "head": { "sha": head, "ref": "deps", "repo": repo },
        "labels": [{ "name": "dependencies" }]
    })
}

#[test]
fn one_github_pull_request_is_read_with_every_costly_fact_a_rule_asks() {
    let pull = github_pull(
        7,
        ("h7", "chore: update dependency serde to 1.0.2"),
        &json!({ "login": "dependabot[bot]", "id": 9, "type": "Bot" }),
        &json!({ "full_name": "O/R" }),
    );
    let answers = vec![
        ok(&pull),
        ok(&json!({ "visibility": "public", "private": false })),
        ok(
            &json!({ "commit": { "sha": "b1" }, "protected": true, "protection": {
                "required_status_checks": { "contexts": ["test"], "checks": [] }
            }}),
        ),
        ok(&json!([])),
        ok(&json!({ "message": metadata("minor") })),
        ok(
            &json!([{ "filename": "Cargo.toml" }, { "filename": "Cargo.lock", "previous_filename": "Cargo.lock" }]),
        ),
        ok(&json!([{ "user": { "login": "r", "id": 3 }, "state": "APPROVED", "commit_id": "h7" }])),
        ok(
            &json!({ "permission": "write", "role_name": "write", "user": { "permissions": { "pull": true, "push": true } } }),
        ),
        ok(
            &json!([{ "before": "h6", "after": "h7", "timestamp": stamp(5), "activity_type": "push" }]),
        ),
        ok(&json!({ "behind_by": 0 })),
        ok(&json!({ "mergeable_state": "clean" })),
        ok(&json!({ "total_count": 1, "check_runs": [
            { "name": "test", "status": "completed", "conclusion": "success" }
        ]})),
        ok(&json!({ "total_count": 0, "statuses": [] })),
    ];
    let (http, read) = read(Forge::GitHub, answers, (EVERY, Some(7)));
    let candidates = read.unwrap();
    let [candidate] = &candidates[..] else {
        panic!("one pull request");
    };
    assert_eq!((candidate.number, candidate.head.as_str()), (7, "h7"));
    assert_eq!(
        candidate.facts,
        Facts {
            author: Some("dependabot[bot]".to_owned()),
            bot: Some(true),
            fork: Some(false),
            labels: vec!["dependencies".to_owned()],
            bumps: Some(vec![bumped("serde", Some(BumpSize::Minor))]),
            paths: Some(vec!["Cargo.lock".to_owned(), "Cargo.toml".to_owned()]),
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
    assert_eq!(asked.len(), 13);
    assert!(asked[4].ends_with("/repos/o/r/git/commits/h7"), "{asked:?}");
    assert!(
        asked[8].contains("/repos/O/R/activity?ref=refs%2Fheads%2Fdeps&direction=desc"),
        "{asked:?}"
    );
}

#[test]
fn a_github_listing_gives_the_bump_its_title_sizes_and_reads_the_message_of_one_it_does_not() {
    let listing = json!([
        github_pull(
            1,
            ("h1", "Bump serde from 1.0.1 to 1.0.2"),
            &json!({ "login": "someone", "id": 1, "type": "User" }),
            &json!({ "full_name": "fork/r" }),
        ),
        github_pull(2, ("h2", ""), &Value::Null, &Value::Null),
    ]);
    let bumps = Needs {
        bumps: true,
        ..Needs::default()
    };
    let answers = vec![ok(&listing), ok(&json!({ "message": "tidy" }))];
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
    let listing = json!([{
        "iid": 1, "web_url": "u", "sha": "h1", "state": "opened",
        "title": "update dependency serde to 2", "labels": ["dependencies"],
        "author": { "id": 4, "username": "renovate-bot" },
        "source_project_id": 2, "target_project_id": 1,
        "source_branch": "renovate/serde", "target_branch": "main"
    }]);
    let job = json!([{ "id": 90, "name": "test", "status": "success" }]);
    let answers = vec![
        ok(&listing),
        ok(&json!({ "visibility": "public" })),
        ok(&json!({ "commit": { "id": "b1" } })),
        ok(&json!({ "message": "Update dependency serde to 2" })),
        ok(&json!([{ "new_path": "Cargo.toml", "old_path": "Cargo.toml" }])),
        ok(&json!({
            "detailed_merge_status": "mergeable",
            "diverged_commits_count": 0,
            "head_pipeline": { "id": 9, "sha": "h1", "status": "success" }
        })),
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
    assert_eq!(candidate.facts.bumps, Some(vec![bumped("serde", None)]));
    assert_eq!(candidate.facts.paths, Some(vec!["Cargo.toml".to_owned()]));
    assert!(
        candidate
            .proved
            .as_ref()
            .is_some_and(|proved| proved.up_to_date)
    );
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert!(asked[3].ends_with("/repository/commits/h1"), "{asked:?}");
    assert!(asked[4].contains("/merge_requests/1/diffs?"), "{asked:?}");
}

#[test]
fn a_forgejo_pull_request_is_read_with_its_commit_s_message_and_statuses() {
    let listing = json!([{
        "number": 1, "html_url": "u", "state": "open", "title": "",
        "head": { "sha": "h1", "ref": "deps", "repo": { "full_name": "o/r" } },
        "base": { "ref": "main" }, "user": { "login": "bot" }, "labels": []
    }]);
    let answers = vec![
        ok(&listing),
        ok(&json!([])),
        ok(&json!({ "private": false, "internal": false })),
        ok(&json!({ "commit": { "id": "b1" }, "enable_status_check": false })),
        ok(&json!({ "commit": { "message": metadata("patch") } })),
        ok(&json!({ "merge_base": "b1", "mergeable": true })),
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
    assert_eq!(
        candidate.facts.bumps,
        Some(vec![bumped("serde", Some(BumpSize::Patch))])
    );
    assert!(candidate.proved.as_ref().is_some_and(|proved| proved.whole));
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert!(asked[4].ends_with("/repos/o/r/git/commits/h1"), "{asked:?}");
}
