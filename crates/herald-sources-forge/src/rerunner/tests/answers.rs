//! What a forge answers of a job, a run and a pull request.

use lunarlight_http::Response;
use serde_json::{Value, json};

use super::ok;

/// `given` and, beside it, what a forge names of every one of its kind.
fn filled(always: Value, given: &Value) -> Value {
    let mut whole = always;
    for (name, value) in given.as_object().unwrap() {
        whole[name] = value.clone();
    }
    whole
}

/// A job as GitHub or GitLab answers one.
pub(super) fn ran(given: &Value) -> Response {
    ok(&filled(
        json!({ "id": 70, "name": "test", "status": "completed" }),
        given,
    ))
}

/// A run as GitHub answers one.
pub(super) fn attempted(attempt: u64) -> Response {
    ok(&json!({ "id": 7, "status": "completed", "run_attempt": attempt }))
}

/// A pull request or a merge request as its forge answers one.
pub(super) fn pulled(given: &Value) -> Response {
    ok(&filled(
        json!({ "number": 5, "iid": 5, "title": "t", "html_url": "https://github.com/o/r/pull/5",
            "web_url": "https://gitlab.example/g/p/-/merge_requests/5",
            "created_at": "2026-11-01T10:00:00Z" }),
        given,
    ))
}

pub(super) fn listed(retried: usize, plain: usize) -> Response {
    let jobs: Vec<Value> = (0..retried)
        .map(|_| json!({ "id": 71, "status": "failed", "name": "test", "retried": true }))
        .chain((0..plain).map(|_| json!({ "id": 72, "status": "success", "name": "lint" })))
        .collect();
    ok(&json!(jobs))
}
