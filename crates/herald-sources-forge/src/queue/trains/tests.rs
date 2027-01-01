use herald_testing::ScriptedHttp;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::*;
use crate::{Forge, SourceOptions};

fn answer(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string().into_bytes())
}

fn origin() -> Origin {
    let options = SourceOptions {
        repository: Some("group/app".to_owned()),
        api: Some("https://gitlab.example/api/v4".to_owned()),
        ..SourceOptions::default()
    };
    Origin::new(Forge::GitLab, &options, "group/app")
}

fn car(iid: u64, status: &str, branch: &str) -> Value {
    json!({ "id": iid * 10, "merge_request": { "iid": iid }, "status": status,
        "target_branch": branch, "created_at": "2026-11-18T10:00:00Z" })
}

fn pulled(number: u64) -> Pull {
    crate::queue::tests::row(Forge::GitLab, &json!({ "iid": number }), None).0
}

fn trains(http: &ScriptedHttp, pulls: &mut [Pull]) -> Result<(), Unpolled> {
    let token = Token::Named(Secret::named("TOKEN", "t"));
    let trained = pollster::block_on(trained(http, (&origin(), Some(&token)), pulls.iter_mut()));
    assert_eq!(
        crate::declared::undeclared(Forge::GitLab, origin().api(), &http.called()),
        Vec::<String>::new()
    );
    trained
}

#[test]
fn each_merge_request_on_a_train_takes_its_place_on_its_target_branch_s_train() {
    let http = ScriptedHttp::new(vec![answer(
        200,
        &json!([
            car(1, "merging", "main"),
            car(2, "fresh", "main"),
            car(3, "idle", "release"),
            car(4, "stale", "main"),
        ]),
    )]);
    let mut pulls = [pulled(2), pulled(3), pulled(4), pulled(5)];
    pulls[3].queue = Some(QueueEntry::entered(None));
    trains(&http, &mut pulls).unwrap();
    let read: Vec<Option<(Option<u64>, QueueState)>> = pulls
        .iter()
        .map(|pull| {
            pull.queue
                .as_ref()
                .map(|entry| (entry.position, entry.state))
        })
        .collect();
    assert_eq!(
        read,
        [
            Some((Some(2), QueueState::Checking)),
            Some((Some(1), QueueState::Queued)),
            Some((Some(3), QueueState::Queued)),
            None,
        ]
    );
    assert_eq!(
        pulls[0].queue.as_ref().and_then(|entry| entry.since),
        Some("2026-11-18T10:00:00Z".parse().unwrap())
    );
    assert_eq!(state("merging"), QueueState::Merging);
    let asked: Vec<String> = http.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(
        asked,
        [
            "https://gitlab.example/api/v4/projects/group%2Fapp/merge_trains?scope=active&sort=asc&per_page=100"
        ]
    );
}

#[test]
fn a_refused_read_is_no_train_unless_it_is_the_rate_limit() {
    let mut pulls = [pulled(2)];
    let http = ScriptedHttp::new(vec![answer(403, &json!({ "message": "403 Forbidden" }))]);
    trains(&http, &mut pulls).unwrap();
    assert_eq!(pulls[0].queue, None);
    let spent = Response {
        most: usize::MAX,
        status: 403,
        headers: Headers::received([("ratelimit-remaining", "0")]),
        body: Some(b"{}".to_vec()),
    };
    for limited in [spent, answer(429, &json!({}))] {
        let http = ScriptedHttp::new(vec![limited]);
        assert_eq!(
            trains(&http, &mut pulls),
            Err(Unpolled::RateLimited(
                "merge train listing could not be read: the forge's rate limit was reached; it did not say when the limit resets".to_owned()
            ))
        );
    }
    let http = ScriptedHttp::new(vec![answer(404, &json!({}))]);
    assert!(matches!(
        trains(&http, &mut pulls),
        Err(Unpolled::Answered { status: 404, .. })
    ));
    let http = ScriptedHttp::new(vec![answer(200, &json!({ "cars": [] }))]);
    assert!(matches!(
        trains(&http, &mut pulls),
        Err(Unpolled::Unreadable(_))
    ));
    let http = ScriptedHttp::new(Vec::new());
    assert!(matches!(
        trains(&http, &mut pulls),
        Err(Unpolled::Unreachable(_))
    ));
}

#[test]
fn a_car_that_names_no_target_branch_fails_the_read_and_a_link_elsewhere_ends_the_first_page() {
    let mut pulls = [pulled(2)];
    let mut unplaced = car(2, "fresh", "main");
    unplaced["target_branch"] = Value::Null;
    let http = ScriptedHttp::new(vec![answer(200, &json!([unplaced]))]);
    assert_eq!(
        trains(&http, &mut pulls),
        Err(Unpolled::Unreadable(
            "merge train listing could not be read: the forge's answer is not the JSON it should be"
                .to_owned()
        ))
    );
    let linked = Response {
        headers: Headers::received([("Link", "<https://elsewhere.example/x>; rel=\"next\"")]),
        ..answer(200, &json!([car(2, "fresh", "main")]))
    };
    let http = ScriptedHttp::new(vec![linked]);
    trains(&http, &mut pulls).unwrap();
    assert!(pulls[0].queue.is_some());
    assert_eq!(http.asked().len(), 1);
}
