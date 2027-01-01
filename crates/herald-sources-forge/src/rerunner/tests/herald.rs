//! A GitLab approval as herald with the source's bot token, the presser's
//! and the bot's roles read with the source's read credential, and what
//! doctor says of it (ADR-0111).

use herald_kinds::{Approval, BotApprover as _, BotApproving};

use super::approving::HEAD;
use super::*;
use crate::rerunner::HeraldApprover;

fn bot_approver(token: Option<&str>) -> HeraldApprover {
    HeraldApprover {
        reads: gitlab(),
        approving: BotApproving {
            token: token.map(|secret| SecretRef {
                secret: secret.to_owned(),
            }),
            least: herald_core::Permission::Maintain,
            committers: true,
        },
    }
}

fn bot() -> Secret<String> {
    Secret::named("HERALD_BOT", "bot-value")
}

#[test]
fn a_presser_s_account_and_role_are_read_with_the_source_s_read_credential() {
    let http = ScriptedHttp::new(vec![
        ok(
            &json!([{ "id": 9, "username": "Other" }, { "id": 7, "username": "Ada", "name": "Ada L" }]),
        ),
        ok(&json!([])),
        ok(&json!({ "id": 7, "access_level": 40 })),
        ok(&json!({ "id": 7, "access_level": 10 })),
        answer(404, &json!({ "message": "404 Not found" })),
        answer(500, &json!({ "message": "500" })),
    ]);
    let approver = bot_approver(Some("HERALD_BOT"));
    let found = |login| pollster::block_on(approver.account(&http, login));
    assert_eq!(found("ada").unwrap(), Some((7, "Ada L".to_owned())));
    assert_eq!(found("ada").unwrap(), None);
    let role = || pollster::block_on(approver.role(&http, ("group/project", 7)));
    assert_eq!(
        role().unwrap(),
        herald_kinds::Holds::Role(herald_core::Permission::Maintain)
    );
    assert_eq!(role().unwrap(), herald_kinds::Holds::Nothing);
    assert_eq!(role().unwrap(), herald_kinds::Holds::Nothing);
    assert!(role().is_err());
    let requests = http.requests();
    let urls: Vec<String> = requests
        .iter()
        .map(|r| r.url.expose().to_string())
        .collect();
    assert_eq!(urls[0], "https://gitlab.example/api/v4/users?username=ada");
    assert_eq!(
        urls[2],
        "https://gitlab.example/api/v4/projects/group%2Fproject/members/all/7"
    );
    for request in &requests {
        assert_eq!(request.method, Method::Get);
        assert_eq!(bearer(request).as_deref(), Some("Bearer read-value"));
    }
}

#[test]
fn the_bot_reads_its_own_user_and_approves_with_its_token() {
    let http = ScriptedHttp::new(vec![
        ok(&json!({ "id": 42, "username": "project_7_bot" })),
        ok(&json!({ "approved_by": [ { "user": { "username": "project_7_bot" } } ] })),
        pulled(&json!({ "sha": HEAD, "state": "opened", "author": { "username": "grace" } })),
    ]);
    let approver = bot_approver(Some("HERALD_BOT"));
    assert_eq!(
        pollster::block_on(approver.user(&http, &bot())).unwrap(),
        (42, "project_7_bot".to_owned())
    );
    let approval = Approval {
        repository: "group/project",
        number: 7,
        head: HEAD,
    };
    assert_eq!(
        pollster::block_on(approver.approved_by(&http, &bot(), approval)).unwrap(),
        vec!["project_7_bot".to_owned()]
    );
    let open = pollster::block_on(approver.head(&http, ("group/project", 7)))
        .unwrap()
        .unwrap();
    assert_eq!(open.head, HEAD);
    let requests = http.requests();
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://gitlab.example/api/v4/user"
    );
    assert_eq!(
        requests[1].url.expose().as_str(),
        "https://gitlab.example/api/v4/projects/group%2Fproject/merge_requests/7/approve"
    );
    assert_eq!(requests[1].method, Method::Post);
    for request in &requests[..2] {
        assert_eq!(bearer(request).as_deref(), Some("Bearer bot-value"));
    }
    assert_eq!(bearer(&requests[2]).as_deref(), Some("Bearer read-value"));
}

#[test]
fn doctor_names_the_bot_s_secret_and_the_unknown_or_the_missing_token_s_fix() {
    let approver = bot_approver(Some("HERALD_BOT"));
    let noted = approver.noted();
    assert_eq!(
        approver.approving().least,
        herald_core::Permission::Maintain
    );
    for said in [
        "HERALD_BOT",
        "maintain or above",
        "Developer",
        "not known until tried",
    ] {
        assert!(noted.contains(said), "{said}");
    }
    assert!(noted.contains("a commit under another name is not caught"));
    let mut allowing = bot_approver(Some("HERALD_BOT"));
    allowing.approving.committers = false;
    let allowed = allowing.noted();
    assert!(allowed.contains("added commits to the merge request (committers = false)"));
    assert!(!allowed.contains("a commit under another name is not caught"));
    let unbotted = bot_approver(None).noted();
    for said in ["no approve_bot", "approve = \"page\"", "maintain or above"] {
        assert!(unbotted.contains(said), "{said}");
    }
}

#[test]
fn a_gitlab_source_approving_as_herald_builds_a_herald_approver_and_no_other_source_does() {
    let botted = |approve| SourceOptions {
        approve,
        approve_bot: Some(crate::ApproveBot {
            token: SecretRef {
                secret: "HERALD_BOT".to_owned(),
            },
            least: None,
            committers: None,
        }),
        ..options(Some("https://gitlab.example/api/v4"))
    };
    let source = |forge, approve| ForgeSource {
        forge,
        options: botted(approve),
        names: None,
        fitted: None,
    };
    let built = source(Forge::GitLab, None).bot_approver(None).unwrap();
    assert_eq!(
        built.approving(),
        &BotApproving {
            token: Some(SecretRef {
                secret: "HERALD_BOT".to_owned(),
            }),
            least: herald_core::Permission::Maintain,
            committers: true,
        }
    );
    assert!(source(Forge::GitLab, None).token_approver(None).is_none());
    assert!(
        source(Forge::GitLab, Some(crate::Approving::Page))
            .bot_approver(None)
            .is_none()
    );
    assert!(source(Forge::GitHub, None).bot_approver(None).is_none());
}

#[test]
fn who_approved_a_merge_request_is_read_with_the_source_s_read_credential() {
    let http = ScriptedHttp::new(vec![
        ok(&json!({
            "approved_by": [ { "user": { "username": "ada" } }, { "user": { "username": "project_7_bot" } } ]
        })),
        ok(&json!({ "approved": false })),
        answer(500, &json!({ "message": "500" })),
    ]);
    let approver = bot_approver(Some("HERALD_BOT"));
    let read = || pollster::block_on(approver.approvers(&http, ("group/project", 7)));
    assert_eq!(
        read().unwrap(),
        vec!["ada".to_owned(), "project_7_bot".to_owned()]
    );
    assert_eq!(read().unwrap(), Vec::<String>::new());
    assert!(read().is_err());
    let requests = http.requests();
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://gitlab.example/api/v4/projects/group%2Fproject/merge_requests/7/approvals"
    );
    assert_eq!(requests[0].method, Method::Get);
    assert_eq!(bearer(&requests[0]).as_deref(), Some("Bearer read-value"));
}

#[test]
fn the_names_on_a_merge_request_s_commits_are_read_with_the_source_s_read_credential_up_to_a_bound()
{
    let commits = |count: usize| -> Vec<Value> {
        (0..count)
            .map(|_| json!({ "author_name": "a", "committer_name": "c" }))
            .collect()
    };
    let http = ScriptedHttp::new(vec![
        ok(&json!([{ "author_name": "Ada L", "committer_name": "Grace" }, {}])),
        ok(&json!(commits(herald_kinds::MOST_COMMITS))),
        ok(&json!(commits(herald_kinds::MOST_COMMITS + 1))),
    ]);
    let approver = bot_approver(Some("HERALD_BOT"));
    let read = || pollster::block_on(approver.committed(&http, ("group/project", 7)));
    assert_eq!(
        read().unwrap(),
        Some(vec![
            "Ada L".to_owned(),
            "Grace".to_owned(),
            String::new(),
            String::new()
        ])
    );
    assert_eq!(read().unwrap(), None);
    assert_eq!(read().unwrap(), None);
    let requests = http.requests();
    assert_eq!(
        requests[0].url.expose().as_str(),
        "https://gitlab.example/api/v4/projects/group%2Fproject/merge_requests/7/commits?per_page=100"
    );
    assert_eq!(bearer(&requests[0]).as_deref(), Some("Bearer read-value"));
}
