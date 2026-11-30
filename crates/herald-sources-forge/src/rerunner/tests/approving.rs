//! The one approval a person signed in through a GitHub App of its own
//! gives with their own token (ADR-0098 decision 7).

use super::*;

fn approver() -> ForgeRerunner {
    let github = github();
    ForgeRerunner {
        signing: Ok(SignIn {
            client_id: "Iv23liApproves".to_owned(),
            scopes: Vec::new(),
            ..github.signing.clone().unwrap()
        }),
        holds: Holds::Approves,
        ..github
    }
}

fn approving_installation(permissions: &Value) -> Value {
    json!({ "app_id": 2, "app_slug": "herald-approves", "client_id": "Iv23liApproves",
        "permissions": permissions })
}

fn exactly() -> Value {
    json!({ "metadata": "read", "pull_requests": "write" })
}

fn approving_app(permissions: &Value) -> Response {
    ok(&json!({ "id": 2, "slug": "herald-approves", "permissions": permissions }))
}

fn signed_in(token: &OperatorToken, answers: Vec<Response>) -> Result<String, Unpolled> {
    let answered = [vec![ok(&json!({ "login": "octocat" }))], answers].concat();
    let http = ScriptedHttp::new(answered);
    pollster::block_on(approver().operator((&http, &http), token, None))
}

#[test]
fn an_approving_sign_in_stands_only_where_github_names_its_token_s_expiry() {
    let device = Device {
        user_code: "WDJB-MJHT".to_owned(),
        verification: "https://github.com/login/device".to_owned(),
        device_code: Secret::new("the device code", "device-value"),
        interval: INTERVAL,
        expires: EXPIRES,
    };
    for (approver, answer, said) in [
        (
            approver(),
            json!({ "access_token": "ghu_value", "expires_in": 28800 }),
            "ghu_value",
        ),
        (
            approver(),
            json!({ "access_token": "ghu_value", "expires_in": 0 }),
            UNEXPIRING,
        ),
        (
            approver(),
            json!({ "access_token": "ghu_value" }),
            UNEXPIRING,
        ),
        (
            github(),
            json!({ "access_token": "gho_value" }),
            "gho_value",
        ),
    ] {
        let http = ScriptedHttp::new(vec![ok(&answer)]);
        let polled = pollster::block_on(approver.polled(&http, &device)).unwrap();
        let shown = match polled {
            Polled::Signed(token) => token.sent().expose().to_owned(),
            Polled::Ended(reason) => reason,
            Polled::Pending | Polled::Slower => String::new(),
        };
        assert_eq!(shown, said);
        let body = String::from_utf8(http.requests()[0].body.clone()).unwrap();
        let client = approver.signing.as_ref().unwrap().client_id.clone();
        assert!(body.starts_with(&format!("client_id={client}&")), "{body}");
    }
}

#[test]
fn an_approving_token_is_an_app_s_user_token_whose_app_holds_the_two_permissions_alone() {
    let exact = approving_installation(&exactly());
    assert_eq!(
        signed_in(
            &app_user(),
            vec![
                installations(std::slice::from_ref(&exact)),
                approving_app(&exactly())
            ]
        )
        .unwrap(),
        "octocat"
    );
    let refused = signed_in(&oauth(), Vec::new());
    assert!(
        matches!(refused, Err(Unpolled::Unreadable(ref reason)) if reason == UNAPPROVING_TOKEN),
        "{refused:?}"
    );
    let reads = json!({ "metadata": "read", "pull_requests": "read" });
    let wider = json!({ "metadata": "read", "pull_requests": "write", "contents": "write" });
    for (answers, said) in [
        (
            vec![installations(&[approving_installation(&reads)])],
            "an installation the operator's token reaches holds {metadata: read, pull_requests: read}",
        ),
        (
            vec![installations(&[approving_installation(&wider)])],
            "contents: write, metadata: read, pull_requests: write}, not pull_requests: write and metadata: read alone",
        ),
        (
            vec![
                installations(std::slice::from_ref(&exact)),
                approving_app(&wider),
            ],
            "the GitHub App the operator signed in through holds {contents: write",
        ),
        (
            vec![installations(&[json!({ "app_id": 3, "app_slug": "other",
                "client_id": "Iv23liOther", "permissions": exactly() })])],
            FOREIGN_APP,
        ),
    ] {
        let refused = signed_in(&app_user(), answers);
        assert!(
            matches!(refused, Err(Unpolled::Unreadable(ref reason)) if reason.contains(said)),
            "{said}: {refused:?}"
        );
    }
}

#[test]
fn an_approval_is_one_review_approving_the_post_s_head_with_the_person_s_token() {
    let approval = Approval {
        repository: "o/r",
        number: 7,
        head: "abc1234",
    };
    let http = ScriptedHttp::new(vec![ok(&json!({ "id": 1, "state": "APPROVED" }))]);
    pollster::block_on(approver().approved(&http, &app_user(), approval)).unwrap();
    let requests = http.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::Post);
    assert_eq!(
        requests[0].url.expose(),
        "https://api.github.com/repos/o/r/pulls/7/reviews"
    );
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body, json!({ "event": "APPROVE", "commit_id": "abc1234" }));
    assert_eq!(
        bearer(&requests[0]).as_deref(),
        Some("Bearer ghu_operator-value")
    );
    let refused = ScriptedHttp::new(vec![answer(
        422,
        &json!({ "message": "Can not approve your own pull request" }),
    )]);
    assert!(pollster::block_on(approver().approved(&refused, &app_user(), approval)).is_err());
    let unnamed = Approval {
        repository: "o/..",
        ..approval
    };
    let unasked = ScriptedHttp::new(Vec::new());
    assert!(pollster::block_on(approver().approved(&unasked, &app_user(), unnamed)).is_err());
    assert_eq!(unasked.requests().len(), 0);
}

#[test]
fn a_github_source_approving_as_the_person_builds_an_approver_through_its_app() {
    let approving = SourceOptions {
        approve: Some(crate::Approving::AsPerson),
        approve_sign_in: Some(crate::ApproveSignIn {
            client_id: "Iv23liApproves".to_owned(),
            web: None,
            least: None,
        }),
        ..options(None)
    };
    let source = |options: SourceOptions| ForgeSource {
        forge: Forge::GitHub,
        options,
        names: None,
    };
    let built = source(approving.clone()).approver(None).unwrap();
    let signing = built.signing().unwrap();
    assert_eq!(signing.client_id, "Iv23liApproves");
    assert_eq!(signing.web, "https://github.com");
    assert!(source(options(None)).approver(None).is_none());
    let gitlab = ForgeSource {
        forge: Forge::GitLab,
        options: approving,
        names: None,
    };
    assert!(gitlab.approver(None).is_none());
}
