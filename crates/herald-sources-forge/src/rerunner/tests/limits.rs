use super::*;

fn limited() -> Response {
    answer(429, &json!({}))
}

fn stopped<T: std::fmt::Debug>(answer: Result<T, Unpolled>, what: &str) {
    match answer {
        Err(Unpolled::RateLimited(reason)) => assert!(reason.contains(what), "{reason}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rate_limited_read_of_a_head_an_operator_or_a_revocation_stops_as_one() {
    let http = ScriptedHttp::new(vec![limited()]);
    stopped(
        pollster::block_on(github().head(&http, ("o/r", 5))),
        "a pull request's head",
    );
    let http = ScriptedHttp::new(vec![limited()]);
    stopped(
        pollster::block_on(github().operator((&http, &http), &oauth(), None)),
        "the signed-in operator",
    );
    let http = ScriptedHttp::new(vec![limited()]);
    stopped(
        pollster::block_on(gitlab().revoked(&http, &OperatorToken::new("operator-value"))),
        "the operator's token revoked",
    );
}

#[test]
fn a_forge_that_is_unavailable_for_a_revocation_is_no_rate_limit() {
    let http = ScriptedHttp::new(vec![answer(503, &json!({}))]);
    let revoked =
        pollster::block_on(gitlab().revoked(&http, &OperatorToken::new("operator-value")));
    assert!(
        matches!(revoked, Err(Unpolled::Answered { status: 503, .. })),
        "{revoked:?}"
    );
}

#[test]
fn a_refused_device_flow_is_told_by_the_forge_s_own_code() {
    let http = ScriptedHttp::new(vec![answer(401, &json!({ "error": "invalid_client" }))]);
    let Err(Unpolled::Unreadable(reason)) = pollster::block_on(github().device(&http)) else {
        panic!("a refusal by its code is unreadable");
    };
    assert!(reason.contains("invalid_client"), "{reason}");
}

#[test]
fn a_wait_for_a_token_the_forge_answers_with_a_server_error_says_its_status() {
    let http = ScriptedHttp::new(vec![
        ok(&json!({
            "device_code": "device-value", "user_code": "WDJB-MJHT",
            "verification_uri": "https://github.com/login/device", "expires_in": 900
        })),
        answer(503, &json!({})),
    ]);
    let device = pollster::block_on(github().device(&http)).unwrap();
    let polled = pollster::block_on(github().polled(&http, &device));
    assert!(
        matches!(polled, Err(Unpolled::Answered { status: 503, .. })),
        "{:?}",
        polled.err()
    );
}
