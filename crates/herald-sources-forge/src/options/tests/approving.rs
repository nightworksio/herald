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

fn tokened(token: crate::ApproveToken) -> SourceOptions {
    SourceOptions {
        approve_sign_in: None,
        approve_token: Some(token),
        ..approving(Some(Approving::AsPerson), None)
    }
}

fn approve_token(expiry: Option<bool>, warn: Option<i64>) -> crate::ApproveToken {
    crate::ApproveToken {
        key: herald_core::SecretRef {
            secret: "HERALD_APPROVE_KEY".to_owned(),
        },
        hand_over: None,
        expiry,
        whose: None,
        warn: warn.map(|hours| herald_core::Duration(jiff::SignedDuration::from_hours(hours))),
    }
}

#[test]
fn a_stored_approve_token_is_a_gitlab_source_s_where_approve_acts_as_the_person_and_no_sign_in_does()
 {
    let token = || approve_token(None, None);
    assert_eq!(tokened(token()).approve_check(Forge::GitLab), Ok(()));
    for forge in [Forge::GitHub, Forge::Forgejo] {
        assert_eq!(
            tokened(token()).approve_check(forge),
            Err(crate::APPROVE_TOKEN_GITLAB.to_owned())
        );
        assert_eq!(tokened(token()).token_approving(forge), None);
    }
    let paged = SourceOptions {
        approve: None,
        ..tokened(token())
    };
    assert_eq!(
        paged.approve_check(Forge::GitLab),
        Err(crate::APPROVE_TOKEN_UNREAD.to_owned())
    );
    assert_eq!(paged.token_approving(Forge::GitLab), None);
    let both = SourceOptions {
        approve_sign_in: Some(approve_sign_in("gitlab-approves", None)),
        ..tokened(token())
    };
    assert_eq!(
        both.approve_check(Forge::GitLab),
        Err(crate::APPROVE_BOTH.to_owned())
    );
}

#[test]
fn a_stored_token_s_warning_is_read_only_where_its_end_is_and_is_a_length() {
    assert_eq!(
        tokened(approve_token(None, Some(7 * 24))).approve_check(Forge::GitLab),
        Err(crate::WARN_UNREAD.to_owned())
    );
    assert_eq!(
        tokened(approve_token(Some(false), Some(7 * 24))).approve_check(Forge::GitLab),
        Err(crate::WARN_UNREAD.to_owned())
    );
    assert_eq!(
        tokened(approve_token(Some(true), Some(0))).approve_check(Forge::GitLab),
        Err(crate::WARN_NONE.to_owned())
    );
    assert_eq!(
        tokened(approve_token(Some(true), Some(7 * 24))).approve_check(Forge::GitLab),
        Ok(())
    );
}

#[test]
fn a_stored_token_is_handed_over_on_the_page_held_to_its_user_with_no_end_read_and_a_fourteen_day_warning_where_absent()
 {
    let defaulted = tokened(approve_token(None, None))
        .token_approving(Forge::GitLab)
        .unwrap();
    assert_eq!(defaulted.key.secret, "HERALD_APPROVE_KEY");
    assert_eq!(defaulted.hand_over, herald_kinds::HandOver::Page);
    assert!(!defaulted.expiry);
    assert!(defaulted.whose);
    assert_eq!(defaulted.warn, jiff::SignedDuration::from_hours(14 * 24));
    let set = tokened(crate::ApproveToken {
        hand_over: Some(crate::HandingOver::Operator),
        whose: Some(false),
        ..approve_token(Some(true), Some(3 * 24))
    })
    .token_approving(Forge::GitLab)
    .unwrap();
    assert_eq!(set.hand_over, herald_kinds::HandOver::Operator);
    assert!(set.expiry);
    assert!(!set.whose);
    assert_eq!(set.warn, jiff::SignedDuration::from_hours(3 * 24));
    let unset = SourceOptions {
        approve_token: None,
        ..tokened(approve_token(None, None))
    };
    assert_eq!(unset.token_approving(Forge::GitLab), None);
}

fn bot(least: Option<Permission>) -> crate::options::ApproveBot {
    crate::options::ApproveBot {
        token: herald_core::SecretRef {
            secret: "BOT".to_owned(),
        },
        least,
        committers: None,
    }
}

fn botted(
    approve: Option<Approving>,
    approve_bot: Option<crate::options::ApproveBot>,
) -> SourceOptions {
    SourceOptions {
        approve_bot,
        ..approving(approve, None)
    }
}

#[test]
fn approving_as_herald_is_a_gitlab_source_s_default_and_reads_a_bot_token_there_alone() {
    use crate::options::{APPROVE_BOT_GITLAB, APPROVE_BOT_UNREAD, AS_HERALD_GITLAB};
    let as_herald = Some(Approving::AsHerald);
    assert_eq!(
        botted(None, None).approves(Forge::GitLab),
        Approving::AsHerald
    );
    for forge in [Forge::GitHub, Forge::Forgejo] {
        assert_eq!(botted(None, None).approves(forge), Approving::Page);
        assert_eq!(
            botted(as_herald, None).approve_check(forge),
            Err(AS_HERALD_GITLAB.to_owned())
        );
        assert_eq!(
            botted(None, Some(bot(None))).approve_check(forge),
            Err(APPROVE_BOT_GITLAB.to_owned())
        );
        assert_eq!(
            botted(as_herald, Some(bot(None))).bot_approving(forge),
            None
        );
    }
    let unrefusing = crate::options::ApproveBot {
        committers: Some(false),
        ..bot(None)
    };
    assert_eq!(
        botted(None, Some(unrefusing))
            .bot_approving(Forge::GitLab)
            .map(|bot| bot.committers),
        Some(false)
    );
    for approve in [Approving::Page, Approving::AsPerson, Approving::AsHerald] {
        assert_eq!(botted(Some(approve), None).approves(Forge::GitLab), approve);
    }
    for approve in [Some(Approving::Page), Some(Approving::AsPerson)] {
        assert_eq!(
            botted(approve, Some(bot(None))).approve_check(Forge::GitLab),
            Err(APPROVE_BOT_UNREAD.to_owned())
        );
        assert_eq!(
            botted(approve, Some(bot(None))).bot_approving(Forge::GitLab),
            None
        );
    }
    for approve in [None, as_herald] {
        assert_eq!(botted(approve, None).approve_check(Forge::GitLab), Ok(()));
        assert_eq!(
            botted(approve, Some(bot(None))).approve_check(Forge::GitLab),
            Ok(())
        );
        assert_eq!(
            botted(approve, None).bot_approving(Forge::GitLab),
            Some(herald_kinds::BotApproving {
                token: None,
                least: Permission::Maintain,
                committers: true,
            })
        );
        assert_eq!(
            botted(approve, Some(bot(Some(Permission::Write)))).bot_approving(Forge::GitLab),
            Some(herald_kinds::BotApproving {
                token: Some(herald_core::SecretRef {
                    secret: "BOT".to_owned(),
                }),
                least: Permission::Write,
                committers: true,
            })
        );
    }
}

#[test]
fn a_bot_token_is_never_the_one_the_source_reads_or_re_runs_with() {
    let named = |secret: &str| herald_core::SecretRef {
        secret: secret.to_owned(),
    };
    let refused = Err(
        "approve_bot.token names the secret BOT, which the source reads or re-runs with; give the bot a token of its own"
            .to_owned(),
    );
    let reading = SourceOptions {
        token: Some(named("BOT")),
        ..botted(None, Some(bot(None)))
    };
    assert_eq!(reading.approve_check(Forge::GitLab), refused);
    let writing = |secret: &str| SourceOptions {
        token: Some(named("READS")),
        write: Some(crate::options::Write {
            token: Some(named(secret)),
            app: None,
            installation: None,
        }),
        ..botted(None, Some(bot(None)))
    };
    assert_eq!(writing("BOT").approve_check(Forge::GitLab), refused);
    assert_eq!(writing("WRITES").approve_check(Forge::GitLab), Ok(()));
}
