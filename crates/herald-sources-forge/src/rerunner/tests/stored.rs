//! A GitLab approval with a person's stored token, and what GitLab says of
//! that token (ADR-0110).

use herald_kinds::{Approval, HandOver, Lifetime, TokenApprover as _, TokenApproving};
use jiff::Timestamp;

use super::approving::HEAD;
use super::*;

fn stored(expiry: bool, hand_over: HandOver) -> StoredApprover {
    bound(expiry, hand_over, true)
}

fn bound(expiry: bool, hand_over: HandOver, whose: bool) -> StoredApprover {
    StoredApprover {
        reads: gitlab(),
        approving: TokenApproving {
            key: SecretRef {
                secret: "HERALD_APPROVE_KEY".to_owned(),
            },
            hand_over,
            expiry,
            whose,
            warn: jiff::SignedDuration::from_hours(14 * 24),
        },
    }
}

fn token() -> Secret<String> {
    Secret::named("the person's Approve token", "approve-value")
}

const APPROVAL: Approval<'static> = Approval {
    repository: "group/project",
    number: 7,
    head: HEAD,
};

#[test]
fn a_stored_token_approves_once_at_the_offer_s_head_and_reads_who_gitlab_names_as_approving() {
    let http = ScriptedHttp::new(vec![ok(&json!({
        "approved": true,
        "approved_by": [ { "user": { "username": "ada" } }, { "user": { "username": "grace" } } ]
    }))]);
    let approver = stored(false, HandOver::Page);
    let named = pollster::block_on(approver.approved_by(&http, &token(), APPROVAL)).unwrap();
    assert_eq!(named, vec!["ada".to_owned(), "grace".to_owned()]);
    let requests = http.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::Post);
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://gitlab.example/api/v4/projects/group%2Fproject/merge_requests/7/approve"
    );
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body, json!({ "sha": HEAD }));
    let authorization = requests[0]
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .map(|(_, value)| value.expose().to_string());
    assert_eq!(authorization.as_deref(), Some("Bearer approve-value"));
    let none = ScriptedHttp::new(vec![ok(&json!({ "approved": false }))]);
    assert_eq!(
        pollster::block_on(approver.approved_by(&none, &token(), APPROVAL)).unwrap(),
        Vec::<String>::new()
    );
    let refused = ScriptedHttp::new(vec![answer(401, &json!({ "message": "401 Unauthorized" }))]);
    assert!(pollster::block_on(approver.approved_by(&refused, &token(), APPROVAL)).is_err());
}

#[test]
fn a_stored_token_s_end_is_the_start_of_its_expiry_day_and_whether_it_works_is_gitlab_s_word() {
    let approver = stored(true, HandOver::Page);
    let http = ScriptedHttp::new(vec![
        ok(
            &json!({ "name": "approve", "scopes": [], "active": true, "expires_at": "2027-01-31", "user_id": 42 }),
        ),
        ok(&json!({ "name": "approve", "scopes": [], "active": false, "expires_at": null })),
    ]);
    let lifetime = pollster::block_on(approver.lifetime(&http, &token())).unwrap();
    assert_eq!(
        lifetime,
        Lifetime {
            active: true,
            expires: Some("2027-01-31T00:00:00Z".parse::<Timestamp>().unwrap()),
            owner: Some(42),
        }
    );
    assert_eq!(
        pollster::block_on(approver.lifetime(&http, &token())).unwrap(),
        Lifetime {
            active: false,
            expires: None,
            owner: None,
        }
    );
    assert_eq!(
        http.requests()[0].url.expose().as_str(),
        "https://gitlab.example/api/v4/personal_access_tokens/self"
    );
}

#[test]
fn doctor_names_how_a_stored_token_is_handed_over_sealed_and_whether_its_end_and_user_are_read() {
    let paged = bound(false, HandOver::Page, false).noted();
    assert!(paged.contains("one-time page"));
    assert!(paged.contains("HERALD_APPROVE_KEY"));
    assert!(paged.contains("herald reads no token's end"));
    assert!(paged.contains("herald reads no token's user before the call"));
    let operated = stored(true, HandOver::Operator).noted();
    assert!(operated.contains("herald approve-token store"));
    assert!(operated.contains("Personal Access Token: Read"));
    assert!(operated.contains("User: Read"));
    assert!(operated.contains("14d") || operated.contains("336h"));
    assert_eq!(
        stored(true, HandOver::Page).approving().warn.as_hours(),
        14 * 24
    );
}

#[test]
fn a_stored_token_names_its_own_user_read_with_the_token_itself() {
    let http = ScriptedHttp::new(vec![
        ok(&json!({ "id": 42, "username": "ada", "name": "Ada" })),
        answer(403, &json!({ "message": "403 Forbidden" })),
    ]);
    let approver = stored(false, HandOver::Page);
    assert_eq!(
        pollster::block_on(approver.user(&http, &token())).unwrap(),
        (42, "ada".to_owned())
    );
    assert!(pollster::block_on(approver.user(&http, &token())).is_err());
    let requests = http.requests();
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://gitlab.example/api/v4/user"
    );
    let authorization = requests[0]
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .map(|(_, value)| value.expose().to_string());
    assert_eq!(authorization.as_deref(), Some("Bearer approve-value"));
}

#[test]
fn a_stored_approver_reads_the_merge_request_as_its_source_does() {
    let http = ScriptedHttp::new(vec![pulled(&json!({
        "state": "opened", "sha": HEAD, "author": { "username": "linus" } }))]);
    let open = pollster::block_on(stored(false, HandOver::Page).head(&http, ("group/project", 7)))
        .unwrap()
        .unwrap();
    assert_eq!(open.head, HEAD);
    assert_eq!(open.author.as_deref(), Some("linus"));
}

#[test]
fn a_gitlab_source_taking_stored_tokens_builds_a_stored_approver_and_no_other_source_does() {
    let taking = SourceOptions {
        approve: Some(crate::Approving::AsPerson),
        approve_token: Some(crate::ApproveToken {
            key: SecretRef {
                secret: "HERALD_APPROVE_KEY".to_owned(),
            },
            hand_over: None,
            expiry: None,
            whose: None,
            warn: None,
        }),
        ..options(Some("https://gitlab.example/api/v4"))
    };
    let source = |forge| ForgeSource {
        forge,
        options: taking.clone(),
        names: None,
        fitted: None,
    };
    let built = source(Forge::GitLab).token_approver(None).unwrap();
    assert_eq!(built.approving().key.secret, "HERALD_APPROVE_KEY");
    assert!(built.approving().whose);
    assert!(source(Forge::GitLab).approver(None).is_none());
    assert!(source(Forge::GitHub).token_approver(None).is_none());
}

#[test]
fn a_stored_token_s_owner_is_named_by_gitlab_s_user_record_read_with_the_source_s_credential() {
    let http = ScriptedHttp::new(vec![ok(&json!({ "id": 42, "username": "ada" }))]);
    let approver = stored(true, HandOver::Page);
    assert_eq!(
        pollster::block_on(approver.username(&http, 42)).unwrap(),
        "ada"
    );
    assert_eq!(
        http.requests()[0].url.expose().as_str(),
        "https://gitlab.example/api/v4/users/42"
    );
    assert_eq!(approver.host(), "gitlab.example");
}
