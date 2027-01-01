use serde_json::{Value, json};

use super::*;
use crate::queue::tests::row;

fn one(fields: &Value, known: Option<Visibility>) -> Pull {
    row(Forge::Forgejo, fields, known).0
}

#[test]
fn a_bare_pull_reads_as_a_private_unasked_one_of_its_repository() {
    let pull = one(&json!({}), None);
    assert_eq!(
        (pull.project.as_str(), pull.repository.as_str()),
        ("r", "o/r")
    );
    assert_eq!(pull.visibility, Visibility::Private);
    assert_eq!((pull.number, pull.title.as_str()), (5, "Fix"));
    assert_eq!(pull.url, "https://codeberg.org/o/r/pulls/5");
    assert_eq!(
        (pull.author.as_deref(), pull.association.as_ref()),
        (None, None)
    );
    assert!(!pull.bot && !pull.draft && !pull.queued());
    assert_eq!(pull.opened.to_string(), "2026-11-18T10:00:00Z");
    assert_eq!(pull.updated.to_string(), "2026-11-18T11:00:00Z");
    assert_eq!(
        (pull.review, pull.checks, pull.mergeable, pull.forge),
        (Review::Unasked, Checks::Absent, Mergeable::Unknown, None)
    );
    assert_eq!((pull.head, pull.unread), (None, false));
    assert_eq!(
        one(&json!({}), Some(Visibility::Public)).visibility,
        Visibility::Public
    );
}

#[test]
fn authors_labels_reviewers_drafts_and_mergeability_are_read() {
    let pull = one(
        &json!({
            "draft": true, "user": { "login": "ann" }, "author_association": "MEMBER",
            "labels": [ { "name": "a" } ],
            "requested_reviewers": [ { "login": "bob" } ], "mergeable": true
        }),
        None,
    );
    assert_eq!(pull.author.as_deref(), Some("ann"));
    assert_eq!(pull.association, Some(Association::Member));
    assert!(pull.draft && !pull.bot);
    assert_eq!(pull.labels, ["a"]);
    assert_eq!(pull.reviewers, ["bob"]);
    assert_eq!(
        (pull.review, pull.mergeable),
        (Review::Requested, Mergeable::Clean)
    );
    assert_eq!(
        one(&json!({ "mergeable": false }), None).mergeable,
        Mergeable::Conflict
    );
    assert!(one(&json!({ "user": { "login": "renovate[bot]" } }), None).bot);
    assert!(
        one(
            &json!({ "user": { "login": "dependabot", "type": "Bot" } }),
            None
        )
        .bot
    );
    assert!(!one(&json!({ "user": { "login": "ann", "type": "User" } }), None).bot);
    assert_eq!(
        one(&json!({ "head": { "ref": "fix", "sha": "abc" } }), None)
            .head
            .as_deref(),
        Some("abc")
    );
    let branched = one(
        &json!({ "head": { "sha": "abc", "ref": "fix" }, "milestone": { "title": "v2.0" } }),
        None,
    );
    assert_eq!(
        (
            branched.head_branch.as_deref(),
            branched.milestone.as_deref()
        ),
        (Some("fix"), Some("v2.0"))
    );
}

#[test]
fn a_title_marking_work_in_progress_is_a_draft_on_forgejo_alone() {
    let wip = json!({ "title": "WIP: fix", "draft": false });
    assert!(row(Forge::Forgejo, &wip, None).0.draft);
    assert!(!row(Forge::GitHub, &wip, None).0.draft);
}

#[test]
fn a_pull_request_that_says_no_time_of_its_last_change_is_refused() {
    let listed = json!([{ "number": 5, "title": "Fix", "state": "open",
        "html_url": "https://codeberg.org/o/r/pulls/5", "created_at": "2026-11-18T10:00:00Z" }]);
    let origin = crate::Origin::new(Forge::GitHub, &crate::SourceOptions::default(), "o/r");
    let mut list = origin
        .paged(None, 100)
        .unwrap()
        .pulls(lunarlight_forge::Which::Open);
    let answer = lunarlight_http::Response::new(
        200,
        lunarlight_http::Headers::new(),
        listed.to_string().into_bytes(),
    );
    let Ok(read) = crate::asked::paged(GITHUB, &mut list, answer) else {
        panic!("the page reads");
    };
    let one = pull(
        (Forge::GitHub, GITHUB),
        &read.items()[0],
        ("r", "o/r"),
        Visibility::Private,
    );
    assert_eq!(
        one.unwrap_err().to_string(),
        "GitHub's listed open pull requests could not be read: the forge's answer is not the JSON it should be"
    );
}

#[test]
fn a_listing_naming_its_repository_s_visibility_keeps_it_apart_and_its_rows_private() {
    let based = |repo: &Value| {
        row(
            Forge::Forgejo,
            &json!({ "base": { "ref": "main", "repo": repo } }),
            None,
        )
    };
    for (repo, named) in [
        (
            json!({ "id": 1, "private": false }),
            Some(Visibility::Public),
        ),
        (
            json!({ "id": 1, "private": true }),
            Some(Visibility::Private),
        ),
        (
            json!({ "id": 1, "private": false, "internal": true }),
            Some(Visibility::Internal),
        ),
        (
            json!({ "id": 1, "visibility": "internal", "private": false }),
            Some(Visibility::Internal),
        ),
        (json!({ "id": 1 }), None),
    ] {
        let (pull, visibility) = based(&repo);
        assert_eq!(visibility, named, "{repo}");
        assert_eq!(pull.visibility, Visibility::Private, "{repo}");
    }
}
