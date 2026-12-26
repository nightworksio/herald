use serde_json::{Value, json};

use super::*;
use crate::importing::tests::{CANARY, Fake, app_key, ended, reached, repository_public};

const GITHUB: &str = "https://api.github.com";
const GITLAB: &str = "https://gitlab.com/api/v4";
const FORGEJO: &str = "https://codeberg.org/api/v1";
const NAME: &str = "HERALD_DISCORD_WEBHOOK";

fn needed() -> Vec<Needed> {
    vec![
        Needed {
            secret: NAME.to_owned(),
            place: "hook 1".to_owned(),
            webhook: true,
        },
        Needed {
            secret: "HERALD_SLACK_TOKEN".to_owned(),
            place: "bot".to_owned(),
            webhook: false,
        },
        Needed {
            secret: "HERALD_OTHER_WEBHOOK".to_owned(),
            place: "hook 9".to_owned(),
            webhook: true,
        },
    ]
}

fn held(holding: Holding) -> Vec<Held> {
    vec![Held {
        key: "hook 1".to_owned(),
        origin: "hook 1 of o/r".to_owned(),
        holding,
    }]
}

fn app(key: &str) -> Credential {
    Credential::App {
        issuer: "12".to_owned(),
        key: Secret::named("APP_KEY", key),
    }
}

fn storing(forge: Forge, api: &str, credential: Credential, replace: bool) -> Storing {
    Storing {
        forge,
        api: api.to_owned(),
        repository: if forge == Forge::GitLab { "g/p" } else { "o/r" }.to_owned(),
        credential,
        replace,
    }
}

fn store(fake: &Fake, storing: &Storing, held: Vec<Held>) -> Result<Lines, String> {
    let scrubber = herald_config::Log::default().scrubber();
    reached(fake, |connect| {
        ended(stored(connect, storing, held, &needed(), &scrubber))
    })
}

fn github(replace: bool) -> Storing {
    storing(Forge::GitHub, GITHUB, app(app_key()), replace)
}

/// GitHub with the App installed as the import asks, the repository's
/// public key and hook 1's configuration as `config`.
fn github_forge(config: &Value) -> Fake {
    let public = repository_public();
    Fake::answering(&[
        (
            &format!("GET {GITHUB}/repos/o/r/installation"),
            200,
            json!({"id": 9, "app_id": 12}),
        ),
        (
            &format!("POST {GITHUB}/app/installations/9/access_tokens"),
            201,
            json!({"token": "minted-value", "expires_at": "2100-01-01T00:00:00Z", "permissions": {"secrets": "write", "repository_hooks": "read", "metadata": "read"}, "repositories": [{"id": 1, "name": "r", "full_name": "o/r"}]}),
        ),
        (
            &format!("GET {GITHUB}/repos/o/r/actions/secrets/public-key"),
            200,
            json!({"key_id": "k1", "key": public}),
        ),
        (
            &format!("GET {GITHUB}/repos/o/r/hooks/1/config"),
            200,
            config.clone(),
        ),
        (
            &format!("GET {GITHUB}/repos/o/r/actions/secrets/{NAME}"),
            200,
            json!({"name": NAME}),
        ),
        (
            &format!("PUT {GITHUB}/repos/o/r/actions/secrets/{NAME}"),
            204,
            Value::Null,
        ),
        (
            &format!("DELETE {GITHUB}/installation/token"),
            204,
            Value::Null,
        ),
    ])
}

#[test]
fn nothing_held_to_store_asks_nothing_and_an_unstorable_url_is_named() {
    let fake = Fake::default();
    assert_eq!(store(&fake, &github(false), Vec::new()), Ok(Vec::new()));
    assert_eq!(
        store(
            &fake,
            &github(false),
            held(Holding::Unstorable("it is masked".to_owned()))
        ),
        Ok(vec![format!(
            "{NAME} is not stored: it is masked; set it to the URL shown on hook 1 of o/r's page in the forge's settings"
        )])
    );
    assert_eq!(fake.seen(), Vec::<String>::new());
}

#[test]
fn an_existing_github_secret_is_kept_unless_replaced() {
    let fake = github_forge(&json!({"url": CANARY}));
    assert_eq!(
        store(&fake, &github(false), held(Holding::GithubHook(1))),
        Ok(vec![format!(
            "{NAME} exists in o/r; it is not replaced without --replace"
        )])
    );
    assert!(!fake.seen().iter().any(|seen| seen.starts_with("PUT ")));
    assert_eq!(
        fake.seen().last().unwrap(),
        &format!("DELETE {GITHUB}/installation/token")
    );
    let fake = github_forge(&json!({"url": CANARY}));
    assert_eq!(
        store(&fake, &github(true), held(Holding::GithubHook(1))),
        Ok(vec![format!("stored {NAME} as an Actions secret of o/r")])
    );
}

#[test]
fn a_hook_naming_no_chat_url_is_named_and_not_stored() {
    for (config, line) in [
        (
            json!({}),
            format!("{NAME} is not stored: GitHub names no URL for hook 1"),
        ),
        (
            json!({"url": "https://ci.example/x"}),
            format!("{NAME} is not stored: ci.example is no chat herald posts to"),
        ),
    ] {
        let fake = github_forge(&config);
        assert_eq!(
            store(&fake, &github(false), held(Holding::GithubHook(1))),
            Ok(vec![line])
        );
    }
}

#[test]
fn each_github_failure_after_the_mint_says_why_and_the_token_is_revoked() {
    let config = json!({"url": CANARY});
    let public_key = format!("GET {GITHUB}/repos/o/r/actions/secrets/public-key");
    for (asked, status, body, why) in [
        (
            public_key.clone(),
            500,
            json!({}),
            "GitHub answered 500 for the repository's public key".to_owned(),
        ),
        (
            public_key.clone(),
            200,
            json!({"key_id": "k1", "key": "%%%"}),
            "the repository's public key is not base64".to_owned(),
        ),
        (
            public_key.clone(),
            200,
            json!({"key_id": "k1", "key": "AAAA"}),
            "a secret could not be sealed: the public key is 3 bytes long, not the 32 of a Curve25519 key".to_owned(),
        ),
        (
            public_key.clone(),
            200,
            json!({"key_id": "k1", "key": lunarlight_crypto::encode_base64(&[0; 32])}),
            "a secret could not be sealed: the key is refused here: its size, or a number in it, is not one this implementation signs, verifies, agrees or seals with".to_owned(),
        ),
        (
            format!("GET {GITHUB}/repos/o/r/hooks/1/config"),
            500,
            json!({}),
            "GitHub answered 500 for hook 1's configuration".to_owned(),
        ),
        (
            format!("GET {GITHUB}/repos/o/r/actions/secrets/{NAME}"),
            403,
            json!({}),
            "GitHub answered 403 for what it was asked of".to_owned(),
        ),
        (
            format!("PUT {GITHUB}/repos/o/r/actions/secrets/{NAME}"),
            422,
            json!({}),
            "a secret was not stored: GitHub answered 422".to_owned(),
        ),
    ] {
        let fake = github_forge(&config);
        fake.answer(&asked, status, &body);
        assert_eq!(
            store(&fake, &github(true), held(Holding::GithubHook(1))),
            Err(why)
        );
        assert_eq!(
            fake.seen().last().unwrap(),
            &format!("DELETE {GITHUB}/installation/token")
        );
    }
}

#[test]
fn a_token_that_is_not_revoked_is_said_with_the_outcome() {
    let fake = github_forge(&json!({"url": CANARY}));
    fake.answer(
        &format!("DELETE {GITHUB}/installation/token"),
        500,
        &json!({}),
    );
    let lines = store(&fake, &github(true), held(Holding::GithubHook(1))).unwrap();
    assert_eq!(lines.len(), 2);
    assert!(lines[1].starts_with("the App's token was not revoked: "));
    assert!(lines[1].ends_with("; it expires within the hour"));
    fake.answer(
        &format!("PUT {GITHUB}/repos/o/r/actions/secrets/{NAME}"),
        500,
        &json!({}),
    );
    let why = store(&fake, &github(true), held(Holding::GithubHook(1))).unwrap_err();
    assert!(
        why.starts_with(
            "a secret was not stored: GitHub answered 500; the App's token was not revoked: "
        ),
        "{why}"
    );
}

#[test]
fn a_token_minted_wider_than_asked_is_never_used_and_revoked() {
    let fake = github_forge(&json!({"url": CANARY}));
    fake.answer(
        &format!("POST {GITHUB}/app/installations/9/access_tokens"),
        201,
        &json!({"token": "minted-value", "expires_at": "2100-01-01T00:00:00Z", "permissions": {"secrets": "write", "repository_hooks": "read", "contents": "write"}, "repositories": [{"id": 1, "name": "r", "full_name": "o/r"}]}),
    );
    let why = store(&fake, &github(true), held(Holding::GithubHook(1))).unwrap_err();
    assert!(
        why.starts_with("the token GitHub minted holds other than "),
        "{why}"
    );
    assert!(!why.contains("revocation"));
    assert_eq!(
        fake.seen().last().unwrap(),
        &format!("DELETE {GITHUB}/installation/token")
    );
    fake.answer(
        &format!("DELETE {GITHUB}/installation/token"),
        500,
        &json!({}),
    );
    let why = store(&fake, &github(true), held(Holding::GithubHook(1))).unwrap_err();
    assert!(why.contains("; its revocation failed: "), "{why}");
}

#[test]
fn an_app_that_mints_nothing_or_a_key_that_signs_nothing_stores_nothing() {
    let fake = github_forge(&json!({"url": CANARY}));
    fake.answer(
        &format!("GET {GITHUB}/repos/o/r/installation"),
        404,
        &json!({}),
    );
    let why = store(&fake, &github(true), held(Holding::GithubHook(1))).unwrap_err();
    assert!(why.starts_with("no token was minted: "), "{why}");
    assert!(why.ends_with(&format!(
        "; the App must be installed on o/r with {}",
        permits::storing(Forge::GitHub)
    )));
    let fake = Fake::default();
    let why = store(
        &fake,
        &storing(Forge::GitHub, GITHUB, app("not a key"), true),
        held(Holding::GithubHook(1)),
    )
    .unwrap_err();
    assert!(
        why.starts_with("the App's private key signs nothing: "),
        "{why}"
    );
    assert_eq!(fake.seen(), Vec::<String>::new());
}

fn token() -> Credential {
    Credential::Token(Secret::named("WRITE", "write-value"))
}

fn url() -> Vec<Held> {
    held(Holding::Url(Secret::named("webhook", CANARY)))
}

/// GitLab with a write token as the import asks, the variable as `exists`.
fn gitlab_forge(exists: u16) -> Fake {
    Fake::answering(&[
        (
            &format!("GET {GITLAB}/personal_access_tokens/self"),
            200,
            json!({"active": true, "scopes": ["api"], "user_id": 7}),
        ),
        (
            &format!("GET {GITLAB}/projects/g%2Fp/members/all/7"),
            200,
            json!({"access_level": 50}),
        ),
        (
            &format!("GET {GITLAB}/projects/g%2Fp/variables/{NAME}"),
            exists,
            json!({"key": NAME, "value": CANARY}),
        ),
        (
            &format!("PUT {GITLAB}/projects/g%2Fp/variables/{NAME}"),
            200,
            json!({"key": NAME, "value": CANARY}),
        ),
    ])
}

#[test]
fn a_gitlab_variable_that_exists_is_kept_or_replaced_in_place() {
    let fake = gitlab_forge(200);
    assert_eq!(
        store(
            &fake,
            &storing(Forge::GitLab, GITLAB, token(), false),
            url()
        ),
        Ok(vec![format!(
            "{NAME} exists in g/p; it is not replaced without --replace"
        )])
    );
    assert_eq!(
        store(&fake, &storing(Forge::GitLab, GITLAB, token(), true), url()),
        Ok(vec![format!(
            "stored {NAME} as a masked CI/CD variable of g/p"
        )])
    );
    assert_eq!(
        fake.seen().last().unwrap(),
        &format!("PUT {GITLAB}/projects/g%2Fp/variables/{NAME}")
    );
    let fake = gitlab_forge(500);
    assert_eq!(
        store(&fake, &storing(Forge::GitLab, GITLAB, token(), true), url()),
        Err("GitLab answered 500 for what it was asked of".to_owned())
    );
    let fake = gitlab_forge(404);
    fake.answer(
        &format!("POST {GITLAB}/projects/g%2Fp/variables"),
        400,
        &json!({}),
    );
    assert_eq!(
        store(&fake, &storing(Forge::GitLab, GITLAB, token(), true), url()),
        Err(format!(
            "a secret was not stored: the forge answered 400; the write token must be {}",
            permits::storing(Forge::GitLab)
        ))
    );
}

#[test]
fn a_gitlab_write_token_is_refused_unless_it_is_what_the_documentation_names() {
    let own = format!("GET {GITLAB}/personal_access_tokens/self");
    let member = format!("GET {GITLAB}/projects/g%2Fp/members/all/7");
    for (asked, status, body, why) in [
        (
            own.clone(),
            401,
            json!({}),
            "GitLab answered 401 for its own record",
        ),
        (
            own.clone(),
            200,
            json!({"active": false, "scopes": ["api"], "user_id": 7}),
            "GitLab says it is not active",
        ),
        (
            own.clone(),
            200,
            json!({"active": true, "scopes": ["api"], "granular_scopes": [{}], "user_id": 7}),
            "it holds granular scopes, which herald does not read",
        ),
        (
            own.clone(),
            200,
            json!({"active": true, "scopes": ["read_api", "api"], "user_id": 7}),
            "it holds read_api, api",
        ),
        (
            own.clone(),
            200,
            json!({"active": true, "user_id": 7}),
            "it holds no scope",
        ),
        (
            own.clone(),
            200,
            json!({"active": true, "scopes": ["api"]}),
            "GitLab names no user for it",
        ),
        (
            member.clone(),
            200,
            json!({"access_level": 30}),
            "its user does not hold the Maintainer role on the project",
        ),
        (
            member.clone(),
            404,
            json!({}),
            "its user does not hold the Maintainer role on the project",
        ),
    ] {
        let fake = gitlab_forge(404);
        fake.answer(&asked, status, &body);
        assert_eq!(
            store(&fake, &storing(Forge::GitLab, GITLAB, token(), true), url()),
            Err(format!(
                "the write token is refused: {why}; it must be {}",
                permits::storing(Forge::GitLab)
            ))
        );
    }
    let fake = gitlab_forge(404);
    fake.answer(&member, 502, &json!({}));
    assert_eq!(
        store(&fake, &storing(Forge::GitLab, GITLAB, token(), true), url()),
        Err("GitLab answered 502 for what it was asked of".to_owned())
    );
    let fake = gitlab_forge(404);
    fake.answer(&own, 200, &json!({"active": "yes"}));
    assert!(
        store(&fake, &storing(Forge::GitLab, GITLAB, token(), true), url())
            .unwrap_err()
            .starts_with("the token's own record could not be read: ")
    );
    let fake = Fake::default();
    assert!(
        store(&fake, &storing(Forge::GitLab, GITLAB, token(), true), url())
            .unwrap_err()
            .starts_with("the token's own record could not be asked: ")
    );
    assert_eq!(
        store(
            &fake,
            &storing(Forge::GitLab, "https://unreachable.example", token(), true),
            url()
        ),
        Err("https://unreachable.example cannot be reached".to_owned())
    );
}

/// Forgejo with the token's user an admin of the repository where `admin`,
/// and two pages of Actions secrets, the second naming the one stored.
fn forgejo_forge(admin: bool) -> Fake {
    let first: Vec<Value> = (1..=50)
        .map(|n| json!({"name": format!("OTHER_{n}")}))
        .collect();
    Fake::answering(&[
        (
            &format!("GET {FORGEJO}/repos/o/r"),
            200,
            json!({"permissions": {"admin": admin, "push": true}}),
        ),
        (
            &format!("GET {FORGEJO}/repos/o/r/actions/secrets?limit=50&page=1"),
            200,
            Value::Array(first),
        ),
        (
            &format!("GET {FORGEJO}/repos/o/r/actions/secrets?limit=50&page=2"),
            200,
            json!([{"name": NAME}]),
        ),
        (
            &format!("PUT {FORGEJO}/repos/o/r/actions/secrets/{NAME}"),
            201,
            Value::Null,
        ),
    ])
}

#[test]
fn a_forgejo_secret_is_found_page_by_page_and_written_where_replaced() {
    let fake = forgejo_forge(true);
    assert_eq!(
        store(
            &fake,
            &storing(Forge::Forgejo, FORGEJO, token(), false),
            url()
        ),
        Ok(vec![format!(
            "{NAME} exists in o/r; it is not replaced without --replace"
        )])
    );
    let fake = forgejo_forge(true);
    assert_eq!(
        store(
            &fake,
            &storing(Forge::Forgejo, FORGEJO, token(), true),
            url()
        ),
        Ok(vec![format!("stored {NAME} as an Actions secret of o/r")])
    );
    let put = fake.requests().pop().unwrap();
    let body: Value = serde_json::from_slice(&put.body).unwrap();
    assert_eq!(body, json!({"data": CANARY}));
    let fake = forgejo_forge(true);
    fake.answer(
        &format!("GET {FORGEJO}/repos/o/r/actions/secrets?limit=50&page=2"),
        200,
        &json!([]),
    );
    assert_eq!(
        store(
            &fake,
            &storing(Forge::Forgejo, FORGEJO, token(), false),
            url()
        ),
        Ok(vec![format!("stored {NAME} as an Actions secret of o/r")])
    );
}

#[test]
fn a_forgejo_store_that_fails_says_why() {
    let fake = forgejo_forge(false);
    assert_eq!(
        store(
            &fake,
            &storing(Forge::Forgejo, FORGEJO, token(), true),
            url()
        ),
        Err(format!(
            "the write token is refused: its user is neither the repository's owner nor an admin of it; it must be {}",
            permits::storing(Forge::Forgejo)
        ))
    );
    let fake = forgejo_forge(true);
    fake.answer(&format!("GET {FORGEJO}/repos/o/r"), 404, &json!({}));
    assert_eq!(
        store(
            &fake,
            &storing(Forge::Forgejo, FORGEJO, token(), true),
            url()
        ),
        Err(format!(
            "the write token is refused: Forgejo answered 404 for the repository; it must be {}",
            permits::storing(Forge::Forgejo)
        ))
    );
    let fake = forgejo_forge(true);
    fake.answer(
        &format!("GET {FORGEJO}/repos/o/r/actions/secrets?limit=50&page=1"),
        403,
        &json!({}),
    );
    assert_eq!(
        store(
            &fake,
            &storing(Forge::Forgejo, FORGEJO, token(), true),
            url()
        ),
        Err("Forgejo answered 403 for the Actions secrets".to_owned())
    );
    let fake = forgejo_forge(true);
    let full: Vec<Value> = (1..=50)
        .map(|n| json!({"name": format!("X_{n}")}))
        .collect();
    for page in 1..=20 {
        fake.answer(
            &format!("GET {FORGEJO}/repos/o/r/actions/secrets?limit=50&page={page}"),
            200,
            &Value::Array(full.clone()),
        );
    }
    assert_eq!(
        store(
            &fake,
            &storing(Forge::Forgejo, FORGEJO, token(), true),
            url()
        ),
        Err("the repository lists more than 1000 Actions secrets".to_owned())
    );
}
