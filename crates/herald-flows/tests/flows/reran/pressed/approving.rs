//! A Review press on a source approving as the person: the presser signed
//! in through the source's approving App, its token's answer naming an
//! expiry and its App holding `pull_requests: write` and `metadata: read`
//! alone, their role and the pull request read right before the step, and
//! one review approving the post's head made with their own token
//! (ADR-0098 decision 7).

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
            json!({ "installations": [{ "app_id": 2, "app_slug": "herald-approves",
                "client_id": "Iv23liApproves", "permissions": permissions }] })
            .to_string(),
        ),
        (
            APPROVING_APP,
            200,
            json!({ "id": 2, "slug": "herald-approves", "permissions": permissions }).to_string(),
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
            json!({ "state": "open", "head": { "sha": head }, "user": { "login": author } })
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
        format!("o\\/open#1 at h1: herald will approve it in your name. {SIGN_IN}")
    );
    let asked = String::from_utf8(started.bodies()[0].clone()).unwrap();
    assert!(asked.starts_with("client_id=Iv23liApproves&"), "{asked}");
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
            read_now(true, ("h1", "author")),
            vec![(REVIEWS, 200, json!({ "state": "APPROVED" }).to_string())],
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
    assert_eq!(body, json!({ "event": "APPROVE", "commit_id": "h1" }));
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
                read_now(true, ("h1", "octocat")),
            ],
            "approval of their own pull request",
        ),
        (
            vec![
                approving_token(Some(28_800)),
                read_now(true, ("h2", "author")),
            ],
            "moved to h2",
        ),
        (
            vec![
                approving_token(Some(28_800)),
                read_now(false, ("h1", "author")),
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
            read_now(true, ("h1", "author")),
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
