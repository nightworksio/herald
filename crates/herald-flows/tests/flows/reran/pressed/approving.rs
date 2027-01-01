//! A Review press on a source approving as the person: the presser signed
//! in through the source's approving App, its token's answer naming an
//! expiry and its App holding `pull_requests: write` and `metadata: read`
//! alone, their role and the pull request read right before the step, and
//! one review approving the post's head made with their own token
//! (ADR-0098 decision 7); on GitLab their token holds the `api` scope alone
//! and is revoked at GitLab once the step is taken (ADR-0109).

use super::*;

const APPROVING_APP: &str = "https://api.github.com/apps/herald-approves";
const REVIEWS: &str = "/repos/o/open/pulls/1/reviews";

fn approving_config(login: &str) -> Config {
    let text = config_text(login).replace(
        "sign_in = { client_id = \"Iv23liClient\" }\n",
        "sign_in = { client_id = \"Iv23liClient\" }\napprove = \"as-person\"\napprove_sign_in = { client_id = \"Iv23liApproves\" }\n",
    );
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn reviewing() -> Offer {
    Offer {
        verb: Verb::Review,
        target: Target {
            job: None,
            head: Some(HEAD.to_owned()),
            ..offer(Confirm::SignIn).target
        },
        ..offer(Confirm::SignIn)
    }
}

fn review(stage: Stage) -> Pressed {
    let mut pressed = pressed(stage);
    pressed.button.verb = Verb::Review;
    pressed
}

/// The approving sign-in's token, `expires_in` named where given, and what
/// reads its login, `octocat`, its one installation and its App, each
/// holding the two permissions alone.
fn approving_token(expires_in: Option<u64>) -> Answers {
    let mut answer = json!({ "access_token": crate::reran::operator() });
    if let Some(seconds) = expires_in {
        answer["expires_in"] = json!(seconds);
    }
    let permissions = json!({ "metadata": "read", "pull_requests": "write" });
    vec![
        (SIGNED, 200, answer.to_string()),
        (
            crate::reran::USER,
            200,
            json!({ "login": "octocat" }).to_string(),
        ),
        (
            crate::reran::INSTALLATIONS,
            200,
            json!({ "installations": [{ "id": 90, "app_id": 2, "app_slug": "herald-approves",
                "client_id": "Iv23liApproves", "permissions": permissions }] })
            .to_string(),
        ),
        (
            APPROVING_APP,
            200,
            json!({ "id": 2, "slug": "herald-approves", "name": "herald", "permissions": permissions }).to_string(),
        ),
    ]
}

/// The presser's role, `push` or not, and `o/open#1` open at `head`, by
/// `author`.
fn read_now(push: bool, (head, author): (&str, &str)) -> Answers {
    vec![
        (
            REPOSITORY,
            200,
            json!({ "permissions": { "push": push } }).to_string(),
        ),
        (
            crate::reran::PULL,
            200,
            json!({ "number": 7, "title": "t", "html_url": "https://github.com/o/r/pull/7",
                "created_at": "2026-11-01T10:00:00Z", "state": "open", "head": { "ref": "topic", "sha": head }, "user": { "login": author } })
                .to_string(),
        ),
    ]
}

/// A Review press on `store` under `config`, signed in, its Done press
/// answered by `done`; and the script of that Done press.
fn approved_through(config: &Config, store: &Failing, done: &[Answers]) -> (Answer, Script) {
    let started = scripted(&[device()]);
    let answer = answered(
        (config, store),
        &started,
        (&review(Stage::Pressed), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        format!("o\\/open#1 at 1111111: herald will approve it in your name. {SIGN_IN}")
    );
    let asked = String::from_utf8(started.bodies()[0].clone()).unwrap();
    assert!(asked == "client_id=Iv23liApproves", "{asked}");
    let script = scripted(done);
    let answer = answered((config, store), &script, (&review(Stage::Done), NOON), true);
    (answer, script)
}

#[test]
fn a_review_press_approving_as_the_person_approves_the_post_s_head_with_their_own_token() {
    let config = approving_config("octocat");
    let store = held(&reviewing());
    let (answer, script) = approved_through(
        &config,
        &store,
        &[
            approving_token(Some(28_800)),
            read_now(true, (HEAD, "author")),
            vec![(
                REVIEWS,
                200,
                json!({ "id": 80, "state": "APPROVED" }).to_string(),
            )],
        ],
    );
    assert_eq!(answer.said, "o\\/open#1 is approved in your name.");
    assert_eq!(kept(&store).pressed, Some(NOON));
    let seen = script.seen();
    assert_eq!(
        seen.last().map(String::as_str),
        Some("POST https://api.github.com/repos/o/open/pulls/1/reviews")
    );
    let body: serde_json::Value = serde_json::from_slice(script.bodies().last().unwrap()).unwrap();
    assert_eq!(body, json!({ "event": "APPROVE", "commit_id": HEAD }));
    let authorization = script
        .asked()
        .last()
        .unwrap()
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .map(|(_, value)| value.clone());
    assert_eq!(
        authorization,
        Some(format!("Bearer {}", crate::reran::operator()))
    );
    let paging = super::config("octocat");
    let paged = answered(
        (&paging, &held(&reviewing())),
        &scripted(&[]),
        (&review(Stage::Pressed), NOON),
        true,
    );
    assert_eq!(
        paged.said,
        "Review [o\\/open#1](https://github.com/o/open/pull/1/files) on its forge."
    );
}

#[test]
fn a_review_press_approves_nothing_for_its_author_a_moved_head_a_reader_or_an_unexpiring_token() {
    let config = approving_config("octocat");
    for (done, said) in [
        (
            vec![
                approving_token(Some(28_800)),
                read_now(true, (HEAD, "octocat")),
            ],
            "approves no pull request in its author",
        ),
        (
            vec![
                approving_token(Some(28_800)),
                read_now(true, ("2222222222222222222222222222222222222222", "author")),
            ],
            "moved to 2222222",
        ),
        (
            vec![
                approving_token(Some(28_800)),
                read_now(false, (HEAD, "author")),
            ],
            "approving a pull request asks for the write role on o\\/open",
        ),
        (
            vec![approving_token(None)],
            "GitHub named no expiry for the token",
        ),
    ] {
        let store = held(&reviewing());
        let (answer, script) = approved_through(&config, &store, &done);
        assert!(answer.said.contains(said), "{said}: {}", answer.said);
        assert!(
            !script.seen().iter().any(|line| line.ends_with(REVIEWS)),
            "{:?}",
            script.seen()
        );
        assert_eq!(kept(&store).pressed, None);
    }
    let store = held(&reviewing());
    let (answer, _) = approved_through(
        &config,
        &store,
        &[
            approving_token(Some(28_800)),
            read_now(true, (HEAD, "author")),
            vec![(
                REVIEWS,
                422,
                json!({ "message": "Unprocessable Entity" }).to_string(),
            )],
        ],
    );
    assert!(
        answer.said.starts_with("Nothing was done:"),
        "{}",
        answer.said
    );
}

const MERGE_REQUEST: &str = "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1";
const APPROVE: &str = "https://gitlab.com/api/v4/projects/g%2Fopen/merge_requests/1/approve";

fn gitlab_approving() -> Config {
    let text = config_text("ada")
        .replace(
            "kind = \"github\"\nrepository = \"o/open\"",
            "kind = \"gitlab\"\nrepository = \"g/open\"",
        )
        .replace("\"github.com\" = \"ada\"", "\"gitlab.com\" = \"ada\"")
        .replace(
            "sign_in = { client_id = \"Iv23liClient\" }\n",
            "sign_in = { client_id = \"Iv23liClient\" }\napprove = \"as-person\"\napprove_sign_in = { client_id = \"gitlab-approves\" }\n",
        );
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

/// A Review press on `g/open!1` at `1111…` signed in through GitLab, its Done
/// press answered by `done`; and the script of that Done press.
fn gitlab_approved_through(done: &[Answers]) -> (Answer, Script, Failing) {
    use super::super::revoked::DEVICE;
    let config = gitlab_approving();
    let reviewing = reviewing();
    let lab = Offer {
        target: Target {
            host: "gitlab.com".to_owned(),
            repository: "g/open".to_owned(),
            ..reviewing.target
        },
        ..reviewing
    };
    let store = held(&lab);
    let started = scripted(&[vec![(
        DEVICE,
        200,
        json!({ "device_code": "device-value", "user_code": "WDJB-MJHT",
            "verification_uri": "https://gitlab.com/oauth/device", "expires_in": 900 })
        .to_string(),
    )]]);
    answered(
        (&config, &store),
        &started,
        (&review(Stage::Pressed), NOON),
        true,
    );
    let asked = String::from_utf8(started.bodies()[0].clone()).unwrap();
    assert_eq!(asked, "client_id=gitlab-approves&scope=api");
    let script = scripted(done);
    let answer = answered(
        (&config, &store),
        &script,
        (&review(Stage::Done), NOON),
        true,
    );
    (answer, script, store)
}

/// The GitLab sign-in's token, holding `scope`, and what reads its login,
/// `ada`.
fn gitlab_token(scope: &serde_json::Value) -> Answers {
    use super::super::revoked::{INFO, SIGNED, USER};
    vec![
        (
            SIGNED,
            200,
            json!({ "access_token": "person-value", "expires_in": 7200 }).to_string(),
        ),
        (
            USER,
            200,
            json!({ "id": 42, "username": "ada" }).to_string(),
        ),
        (INFO, 200, json!({ "scope": scope }).to_string()),
    ]
}

/// The presser's Developer role on `g/open` and `g/open!1` open at `1111…`,
/// by `author`.
fn gitlab_read_now(author: &str) -> Answers {
    vec![
        (
            "https://gitlab.com/api/v4/projects/g%2Fopen",
            200,
            json!({ "permissions": { "project_access": { "access_level": 30 } } }).to_string(),
        ),
        (
            MERGE_REQUEST,
            200,
            json!({ "iid": 7, "title": "t", "web_url": "https://gitlab.com/o/r/-/merge_requests/7",
                "created_at": "2026-11-01T10:00:00Z", "state": "opened", "sha": HEAD, "author": { "username": author } }).to_string(),
        ),
    ]
}

#[test]
fn a_gitlab_review_press_approves_with_the_person_s_api_token_and_revokes_it_after() {
    use super::super::revoked::REVOKE;
    let (answer, script, store) = gitlab_approved_through(&[
        gitlab_token(&json!(["api"])),
        gitlab_read_now("author"),
        vec![
            (APPROVE, 201, json!({ "approved": true }).to_string()),
            (REVOKE, 200, json!({}).to_string()),
        ],
    ]);
    assert_eq!(answer.said, "g\\/open#1 is approved in your name.");
    assert_eq!(answer.trouble, None);
    assert_eq!(kept(&store).pressed, Some(NOON));
    let seen = script.seen();
    assert_eq!(
        &seen[seen.len() - 2..],
        [format!("POST {APPROVE}"), format!("POST {REVOKE}")]
    );
    let bodies = script.bodies();
    let body: serde_json::Value = serde_json::from_slice(&bodies[bodies.len() - 2]).unwrap();
    assert_eq!(body, json!({ "sha": HEAD }));
    assert_eq!(
        String::from_utf8(bodies[bodies.len() - 1].clone()).unwrap(),
        "token=person-value&client_id=gitlab-approves"
    );
}

#[test]
fn a_gitlab_review_press_approves_nothing_for_a_wider_token_or_its_author_and_revokes_the_token() {
    use super::super::revoked::REVOKE;
    let revoked = vec![(REVOKE, 200, json!({}).to_string())];
    for (done, said) in [
        (
            vec![gitlab_token(&json!(["api", "sudo"])), revoked.clone()],
            "not api alone",
        ),
        (
            vec![
                gitlab_token(&json!(["api"])),
                gitlab_read_now("ada"),
                revoked.clone(),
            ],
            "approves no pull request in its author",
        ),
        (
            vec![
                gitlab_token(&json!(["api"])),
                vec![
                    gitlab_read_now("ada").remove(0),
                    (
                        MERGE_REQUEST,
                        200,
                        json!({ "iid": 7, "title": "t", "web_url": "https://gitlab.com/o/r/-/merge_requests/7",
                "created_at": "2026-11-01T10:00:00Z", "state": "opened", "sha": HEAD }).to_string(),
                    ),
                ],
                revoked.clone(),
            ],
            "names no author",
        ),
    ] {
        let (answer, script, store) = gitlab_approved_through(&done);
        assert!(answer.said.contains(said), "{said}: {}", answer.said);
        let seen = script.seen();
        assert!(
            !seen.iter().any(|line| line.ends_with("/approve")),
            "{seen:?}"
        );
        assert_eq!(seen.last(), Some(&format!("POST {REVOKE}")));
        assert_eq!(kept(&store).pressed, None);
    }
}

#[test]
fn a_gitlab_review_press_revokes_a_token_gitlab_named_no_expiry_for_and_approves_nothing() {
    use super::super::revoked::{REVOKE, SIGNED};
    let (answer, script, store) = gitlab_approved_through(&[vec![
        (
            SIGNED,
            200,
            json!({ "access_token": "person-value" }).to_string(),
        ),
        (REVOKE, 200, json!({}).to_string()),
    ]]);
    assert!(answer.said.contains("named no expiry"), "{}", answer.said);
    let seen = script.seen();
    assert!(
        !seen.iter().any(|line| line.ends_with("/approve")),
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&format!("POST {REVOKE}")));
    let bodies = script.bodies();
    assert_eq!(
        String::from_utf8(bodies[bodies.len() - 1].clone()).unwrap(),
        "token=person-value&client_id=gitlab-approves"
    );
    assert_eq!(kept(&store).pressed, None);
}
