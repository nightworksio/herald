//! The one approval a person signed in through a GitHub App or a GitLab
//! application of its own gives with their own token (ADR-0098 decision 7,
//! ADR-0109).

use super::*;
use crate::options::GITLAB_APPROVE_SCOPE;
use herald_kinds::{Approval, Approver as _};

/// The head of the pull request approved.
pub(super) const HEAD: &str = "abcabcabcabcabcabcabcabcabcabcabcabcabca";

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
    json!({ "id": 91, "app_id": 2, "app_slug": "herald-approves", "client_id": "Iv23liApproves",
        "permissions": permissions })
}

fn exactly() -> Value {
    json!({ "metadata": "read", "pull_requests": "write" })
}

fn approving_app(permissions: &Value) -> Response {
    ok(&json!({ "id": 2, "slug": "herald-approves", "name": "herald", "permissions": permissions }))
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
        device_code: Secret::named("the device code", "device-value"),
        interval: SignedDuration::from_secs(5),
        expires: SignedDuration::from_mins(15),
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
        assert!(body.ends_with(&format!("&client_id={client}")), "{body}");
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
            vec![installations(&[
                json!({ "id": 92, "app_id": 3, "app_slug": "other",
                "client_id": "Iv23liOther", "permissions": exactly() }),
            ])],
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
        head: HEAD,
    };
    let http = ScriptedHttp::new(vec![ok(&json!({ "id": 1, "state": "APPROVED" }))]);
    pollster::block_on(approver().approved(&http, &app_user(), approval)).unwrap();
    let requests = http.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::Post);
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://api.github.com/repos/o/r/pulls/7/reviews"
    );
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body, json!({ "event": "APPROVE", "commit_id": HEAD }));
    assert_eq!(
        bearer(&requests[0]).as_deref(),
        Some("Bearer ghu_operator-value")
    );
    let odd = ScriptedHttp::new(vec![ok(&json!({ "state": "APPROVED" }))]);
    pollster::block_on(approver().approved(&odd, &app_user(), approval)).unwrap();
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
        fitted: None,
    };
    let built = source(approving.clone()).approver(None).unwrap();
    let signing = built.signing().unwrap();
    assert_eq!(signing.client_id, "Iv23liApproves");
    assert_eq!(signing.web, "https://github.com");
    assert!(source(options(None)).approver(None).is_none());
    let forgejo = ForgeSource {
        forge: Forge::Forgejo,
        options: approving,
        names: None,
        fitted: None,
    };
    assert!(forgejo.approver(None).is_none());
}

fn gitlab_approver() -> ForgeRerunner {
    let approving = SourceOptions {
        approve: Some(crate::Approving::AsPerson),
        approve_sign_in: Some(crate::ApproveSignIn {
            client_id: "gitlab-approves".to_owned(),
            web: None,
            least: None,
        }),
        ..options(Some("https://gitlab.example/api/v4"))
    };
    let source = ForgeSource {
        forge: Forge::GitLab,
        options: approving.clone(),
        names: None,
        fitted: None,
    };
    let built = source.approver(None).unwrap();
    let signing = built.signing().unwrap();
    assert_eq!(signing.client_id, "gitlab-approves");
    assert_eq!(signing.web, "https://gitlab.example");
    assert_eq!(signing.scopes, vec![GITLAB_APPROVE_SCOPE.to_owned()]);
    ForgeRerunner {
        signing: approving.approving(Forge::GitLab).ok_or(""),
        holds: Holds::Approves,
        ..gitlab()
    }
}

#[test]
fn a_gitlab_approving_sign_in_asks_for_the_api_scope_and_stands_only_where_gitlab_names_an_expiry()
{
    let http = ScriptedHttp::new(vec![ok(&json!({
        "device_code": "device-value", "user_code": "WDJB-MJHT",
        "verification_uri": "https://gitlab.example/oauth/device", "expires_in": 900 }))]);
    pollster::block_on(gitlab_approver().device(&http)).unwrap();
    let requests = http.requests();
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://gitlab.example/oauth/authorize_device"
    );
    assert_eq!(
        String::from_utf8(requests[0].body.clone()).unwrap(),
        "client_id=gitlab-approves&scope=api"
    );
    let device = Device {
        user_code: "WDJB-MJHT".to_owned(),
        verification: "https://gitlab.example/oauth/device".to_owned(),
        device_code: Secret::named("the device code", "device-value"),
        interval: SignedDuration::from_secs(5),
        expires: SignedDuration::from_mins(15),
    };
    let revoked = || ok(&json!({}));
    let unrevoked = || answer(400, &json!({}));
    let refused = format!("{UNEXPIRING_GITLAB}; herald could not revoke it: ");
    for (answers, said) in [
        (
            vec![ok(
                &json!({ "access_token": "person-value", "expires_in": 7200 }),
            )],
            "person-value".to_owned(),
        ),
        (
            vec![ok(&json!({ "access_token": "person-value" })), revoked()],
            UNEXPIRING_GITLAB.to_owned(),
        ),
        (
            vec![
                ok(&json!({ "access_token": "person-value", "expires_in": 0 })),
                revoked(),
            ],
            UNEXPIRING_GITLAB.to_owned(),
        ),
        (
            vec![ok(&json!({ "access_token": "person-value" })), unrevoked()],
            refused,
        ),
    ] {
        let asked = answers.len();
        let http = ScriptedHttp::new(answers);
        let polled = pollster::block_on(gitlab_approver().polled(&http, &device)).unwrap();
        let shown = match polled {
            Polled::Signed(token) => token.sent().expose().to_owned(),
            Polled::Ended(reason) => reason,
            Polled::Pending | Polled::Slower => String::new(),
        };
        assert!(shown.starts_with(&said), "{said}: {shown}");
        let requests = http.requests();
        assert_eq!(requests.len(), asked);
        if asked == 2 {
            assert_eq!(
                requests[1].url.expose().as_str(),
                "https://gitlab.example/oauth/revoke"
            );
            assert_eq!(
                String::from_utf8(requests[1].body.clone()).unwrap(),
                "token=person-value&client_id=gitlab-approves"
            );
        }
    }
}

#[test]
fn a_gitlab_approving_token_holds_the_api_scope_alone() {
    let token = OperatorToken::new("person-value");
    let signed_in = |scope: Value| {
        let http = ScriptedHttp::new(vec![
            ok(&json!({ "id": 42, "username": "maintainer" })),
            ok(&json!({ "scope": scope, "expires_in": 7200 })),
        ]);
        let named = pollster::block_on(gitlab_approver().operator((&http, &http), &token, None));
        let requests = http.requests();
        assert_eq!(
            requests[0].url.expose().as_str(),
            "https://gitlab.example/api/v4/user"
        );
        assert_eq!(
            requests[1].url.expose().as_str(),
            "https://gitlab.example/oauth/token/info"
        );
        named
    };
    assert_eq!(signed_in(json!(["api"])).unwrap(), "maintainer");
    for (scope, said) in [
        (
            json!(["api", "sudo"]),
            "GitLab names the scopes api, sudo for the token, not api alone",
        ),
        (
            json!(["read_api"]),
            "GitLab names the scopes read_api for the token, not api alone",
        ),
        (
            json!([]),
            "GitLab names the scopes none for the token, not api alone",
        ),
    ] {
        let refused = signed_in(scope);
        assert!(
            matches!(refused, Err(Unpolled::Unreadable(ref reason)) if reason.contains(said)),
            "{said}: {refused:?}"
        );
    }
}

#[test]
fn a_gitlab_approval_is_one_approve_call_at_the_post_s_head_with_the_person_s_token() {
    let token = OperatorToken::new("person-value");
    let approval = Approval {
        repository: "group/project",
        number: 7,
        head: HEAD,
    };
    let http = ScriptedHttp::new(vec![ok(&json!({ "id": 1, "approved": true }))]);
    pollster::block_on(gitlab_approver().approved(&http, &token, approval)).unwrap();
    let requests = http.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::Post);
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://gitlab.example/api/v4/projects/group%2Fproject/merge_requests/7/approve"
    );
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body, json!({ "sha": HEAD }));
    assert_eq!(bearer(&requests[0]).as_deref(), Some("Bearer person-value"));
    let moved = ScriptedHttp::new(vec![answer(
        409,
        &json!({ "message": "SHA does not match HEAD of source branch" }),
    )]);
    assert!(pollster::block_on(gitlab_approver().approved(&moved, &token, approval)).is_err());
}

#[test]
fn an_approver_names_where_the_person_signs_in_what_their_token_reaches_and_how_long_it_lasts() {
    let github = approver().noted();
    assert!(
        github.starts_with("they sign in at https://github.com through the GitHub App Iv23liApproves, which must hold pull_requests: write and metadata: read alone"),
        "{github}"
    );
    assert!(
        github.contains("must hold write or above on the repository"),
        "{github}"
    );
    let gitlab = gitlab_approver().noted();
    assert!(
        gitlab.starts_with("they sign in at https://gitlab.example through the GitLab application gitlab-approves, which must have the device flow turned on and the api scope alone"),
        "{gitlab}"
    );
    assert!(
        gitlab.contains("The api scope reaches everything they may do through GitLab's API"),
        "{gitlab}"
    );
    assert!(
        gitlab.contains("revoked at GitLab right after it"),
        "{gitlab}"
    );
    let unsigned = ForgeRerunner {
        signing: Err(herald_kinds::UNSIGNED),
        ..gitlab_approver()
    };
    assert_eq!(unsigned.noted(), "");
}
