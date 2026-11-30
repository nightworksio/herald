//! How Approve acts: by the review page, or as the person through an App or
//! application of its own.

use herald_core::Permission;

use super::*;
use crate::options::{
    APPROVE_SIGN_IN_READS, APPROVE_SIGN_IN_UNREAD, APPROVE_UNSIGNED, APPROVE_UNSIGNED_GITLAB,
    ApproveSignIn, Approving, GITLAB_APPROVE_SCOPE, SignIn, UNAPPROVING,
};

fn approve_sign_in(client_id: &str, web: Option<&str>) -> ApproveSignIn {
    ApproveSignIn {
        client_id: client_id.to_owned(),
        web: web.map(ToOwned::to_owned),
        least: None,
    }
}

fn approving(approve: Option<Approving>, sign_in: Option<ApproveSignIn>) -> SourceOptions {
    SourceOptions {
        repository: Some("o/r".to_owned()),
        approve,
        approve_sign_in: sign_in,
        sign_in: Some(SignIn {
            client_id: "Iv23liReads".to_owned(),
            scopes: None,
            web: None,
            least: None,
        }),
        ..SourceOptions::default()
    }
}

#[test]
fn approving_as_the_person_is_a_github_or_gitlab_source_s_through_an_app_of_its_own() {
    let as_person = Some(Approving::AsPerson);
    let app = || Some(approve_sign_in("Iv23liApproves", None));
    for forge in [Forge::GitHub, Forge::GitLab, Forge::Forgejo] {
        assert_eq!(approving(None, None).approve_check(forge), Ok(()));
        assert_eq!(
            approving(Some(Approving::Page), None).approve_check(forge),
            Ok(())
        );
        assert_eq!(
            approving(Some(Approving::Page), app()).approve_check(forge),
            Err(APPROVE_SIGN_IN_UNREAD.to_owned())
        );
        assert_eq!(
            approving(None, app()).approve_check(forge),
            Err(APPROVE_SIGN_IN_UNREAD.to_owned())
        );
    }
    assert_eq!(
        approving(as_person, None).approve_check(Forge::Forgejo),
        Err(UNAPPROVING.to_owned())
    );
    assert_eq!(
        approving(as_person, app()).approve_check(Forge::Forgejo),
        Err(UNAPPROVING.to_owned())
    );
    assert_eq!(
        approving(as_person, None).approve_check(Forge::GitHub),
        Err(APPROVE_UNSIGNED.to_owned())
    );
    assert_eq!(
        approving(as_person, None).approve_check(Forge::GitLab),
        Err(APPROVE_UNSIGNED_GITLAB.to_owned())
    );
    for forge in [Forge::GitHub, Forge::GitLab] {
        assert_eq!(approving(as_person, app()).check(forge), Ok(()));
        assert_eq!(
            approving(as_person, Some(approve_sign_in("Iv23liReads", None))).approve_check(forge),
            Err(APPROVE_SIGN_IN_READS.to_owned())
        );
    }
    let unread = SourceOptions {
        sign_in: None,
        ..approving(as_person, app())
    };
    assert_eq!(unread.approve_check(Forge::GitHub), Ok(()));
    let refused = approving(as_person, Some(approve_sign_in("not a client", None)))
        .approve_check(Forge::GitHub)
        .unwrap_err();
    assert!(
        refused.contains("\"not a client\" is not a client id"),
        "{refused}"
    );
    let refused = approving(
        as_person,
        Some(approve_sign_in("Iv23liApproves", Some("github.com"))),
    )
    .approve_check(Forge::GitHub)
    .unwrap_err();
    assert!(
        refused.contains("\"github.com\" is not a web address"),
        "{refused}"
    );
    let enterprise = Some(approve_sign_in(
        "Iv23liApproves",
        Some("https://ghes.example"),
    ));
    assert_eq!(
        approving(as_person, enterprise).approve_check(Forge::GitHub),
        Ok(())
    );
}

#[test]
fn a_person_approving_signs_in_at_the_api_s_web_root_or_the_one_given() {
    let as_person = Some(Approving::AsPerson);
    let app = Some(approve_sign_in("Iv23liApproves", None));
    assert_eq!(approving(None, app.clone()).approving(Forge::GitHub), None);
    assert_eq!(approving(as_person, None).approving(Forge::GitHub), None);
    assert_eq!(
        approving(as_person, app.clone()).approving(Forge::Forgejo),
        None
    );
    let gitlab = SourceOptions {
        api: Some("https://gitlab.example/api/v4".to_owned()),
        ..approving(as_person, app.clone())
    };
    let signing = gitlab.approving(Forge::GitLab).unwrap();
    assert_eq!(signing.web, "https://gitlab.example");
    assert_eq!(signing.scopes, vec![GITLAB_APPROVE_SCOPE.to_owned()]);
    assert_eq!(signing.least, Permission::Write);
    let signing = approving(as_person, app).approving(Forge::GitHub).unwrap();
    assert_eq!(signing.web, "https://github.com");
    assert_eq!(signing.client_id, "Iv23liApproves");
    assert_eq!(signing.scopes, Vec::<String>::new());
    assert_eq!(signing.least, Permission::Write);
    let enterprise = SourceOptions {
        api: Some("https://ghes.example/api/v3".to_owned()),
        approve_sign_in: Some(ApproveSignIn {
            least: Some(Permission::Maintain),
            ..approve_sign_in("Iv23liApproves", None)
        }),
        ..approving(as_person, None)
    };
    let signing = enterprise.approving(Forge::GitHub).unwrap();
    assert_eq!(signing.web, "https://ghes.example");
    assert_eq!(signing.least, Permission::Maintain);
    let given = approving(
        as_person,
        Some(approve_sign_in(
            "Iv23liApproves",
            Some("https://acme.ghe.com/"),
        )),
    );
    assert_eq!(
        given.approving(Forge::GitHub).unwrap().web,
        "https://acme.ghe.com"
    );
}
