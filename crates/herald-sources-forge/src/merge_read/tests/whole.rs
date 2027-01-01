//! Whole answers of the forges, each changed by what a test is about.

use serde_json::{Value, json};

use super::{LABEL, stamp};

pub(crate) const H0: &str = "0000000000000000000000000000000000000a00";
pub(crate) const H1: &str = "1111111111111111111111111111111111111111";
pub(crate) const H2: &str = "2222222222222222222222222222222222222222";
pub(crate) const H3: &str = "3333333333333333333333333333333333333333";
pub(crate) const H4: &str = "4444444444444444444444444444444444444444";
pub(crate) const H6: &str = "6666666666666666666666666666666666666666";
pub(crate) const H7: &str = "7777777777777777777777777777777777777777";
pub(crate) const H9: &str = "9999999999999999999999999999999999999999";
pub(crate) const B1: &str = "b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1";

/// The sha a commit numbered `index` is given.
pub(crate) fn sha(index: usize) -> String {
    format!("{index:040x}")
}

/// `whole` with each member of `changed` in place of its own.
pub(crate) fn with(mut whole: Value, changed: &Value) -> Value {
    for (name, value) in changed.as_object().unwrap() {
        whole[name] = value.clone();
    }
    whole
}

/// The account of the id `id` and the login `login`, as GitHub names one.
pub(crate) fn hub_user(login: &str, id: u64) -> Value {
    json!({ "login": login, "id": id, "node_id": format!("U_{id}"), "type": "User", "site_admin": false })
}

/// The open pull request `number` of `o/r` into `main`, its head `head` on
/// the branch `feature` of the repository itself.
pub(crate) fn hub_pull(number: u64, head: &str) -> Value {
    json!({
        "id": 1000 + number, "number": number, "node_id": format!("PR_{number}"),
        "html_url": format!("https://github.com/o/r/pull/{number}"),
        "state": "open", "locked": false, "draft": false, "title": "A change", "body": null,
        "created_at": stamp(0), "updated_at": stamp(0), "closed_at": null, "merged_at": null,
        "user": hub_user("author", 1), "labels": [],
        "head": { "ref": "feature", "sha": head, "repo": { "id": 1, "full_name": "o/r" } },
        "base": { "ref": "main", "sha": B1, "repo": { "id": 1, "full_name": "o/r" } },
    })
}

/// A label, as GitHub and Forgejo name one.
pub(crate) fn hub_label(name: &str) -> Value {
    json!({ "id": 5, "name": name, "color": "ededed" })
}

/// The open merge request `iid` into `main`, its head `head`.
pub(crate) fn lab_merge(iid: u64, head: &str) -> Value {
    json!({
        "id": 1000 + iid, "iid": iid, "project_id": 1, "title": "A change", "description": null,
        "web_url": format!("https://gitlab.com/o/r/-/merge_requests/{iid}"), "state": "opened",
        "created_at": stamp(0), "updated_at": stamp(0), "merged_at": null, "closed_at": null,
        "source_branch": "feature", "target_branch": "main", "source_project_id": 1,
        "target_project_id": 1, "author": lab_user("author", 1), "labels": [], "draft": false,
        "sha": head, "detailed_merge_status": "mergeable", "has_conflicts": false,
        "merge_when_pipeline_succeeds": false,
    })
}

/// The account of the id `id` and the username `username`, as GitLab names
/// one.
pub(crate) fn lab_user(username: &str, id: u64) -> Value {
    json!({ "id": id, "username": username, "name": username, "state": "active" })
}

/// The repository `o/r`, as GitHub and Forgejo describe it.
pub(crate) fn hub_repository() -> Value {
    json!({
        "id": 1, "name": "r", "full_name": "o/r", "html_url": "https://github.com/o/r",
        "private": false, "default_branch": "main", "owner": { "login": "o", "id": 2, "type": "Organization" },
    })
}

/// The project `o/r`, as GitLab describes it.
pub(crate) fn lab_project() -> Value {
    json!({
        "id": 1, "name": "r", "path": "r", "path_with_namespace": "o/r",
        "web_url": "https://gitlab.com/o/r", "visibility": "public", "default_branch": "main",
        "namespace": { "id": 2, "kind": "group", "full_path": "o" },
    })
}

/// The branch `main` at `head`, as GitHub describes it.
pub(crate) fn hub_branch(head: &str) -> Value {
    json!({ "name": "main", "commit": { "sha": head }, "protected": false })
}

/// The branch `main` at `head`, as GitLab and Forgejo describe it.
pub(crate) fn lab_branch(head: &str) -> Value {
    json!({ "name": "main", "commit": { "id": head }, "protected": false })
}

/// GitHub's event `event` of [`LABEL`] by `actor` at `minute`.
pub(crate) fn hub_event(event: &str, actor: &Value, minute: u32) -> Value {
    json!({ "id": minute, "event": event, "actor": actor, "created_at": stamp(minute), "label": { "name": LABEL, "color": "ededed" } })
}

/// The comment `body` by `user` at `minute`, as GitHub and Forgejo list
/// one.
pub(crate) fn hub_comment(user: &Value, body: &str, minute: u32) -> Value {
    json!({ "id": minute, "html_url": "https://github.com/o/r/pull/1#issuecomment", "user": user, "body": body, "created_at": stamp(minute), "updated_at": stamp(minute) })
}

/// The note `body` by `author` at `minute`, as GitLab lists one.
pub(crate) fn lab_note(author: &Value, body: &str, minute: u32) -> Value {
    json!({ "id": minute, "author": author, "body": body, "created_at": stamp(minute), "updated_at": stamp(minute), "system": false })
}

/// The review in the state `state` by `user` of the commit `commit`.
pub(crate) fn hub_review(user: &Value, state: &str, commit: &str) -> Value {
    json!({ "id": 80, "user": user, "body": "", "state": state, "commit_id": commit, "submitted_at": stamp(8) })
}

/// The commit `sha` whose message is `message`, as GitHub and Forgejo
/// describe it.
pub(crate) fn hub_commit(sha: &str, message: &str) -> Value {
    let person = json!({ "name": "A", "email": "a@example.com", "date": stamp(0) });
    json!({
        "sha": sha, "html_url": format!("https://github.com/o/r/commit/{sha}"),
        "commit": { "message": message, "author": person, "committer": person, "verification": { "verified": false } },
        "author": null, "parents": [{ "sha": H1 }],
    })
}
