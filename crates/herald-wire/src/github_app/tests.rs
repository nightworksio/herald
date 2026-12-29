use herald_core::itself::USER_AGENT;
use herald_core::media;
use herald_testing::{FakeSigner, ScriptedHttp, rsa_key, unscripted};
use lunarlight_crypto::decode_base64url;
use lunarlight_http::{Headers, Response};
use serde_json::{Value, json};

use super::*;

const API: &str = "https://api.github.com";

fn answer(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string().into_bytes())
}

fn token() -> Value {
    json!({ "token": "ghs_minted", "expires_at": "2026-11-16T13:00:00Z" })
}

fn jwt_of() -> Secret<String> {
    Secret::named("JWT", "header.claims.signature")
}

fn mint(
    scripted: &ScriptedHttp,
    installation: Installation<'_>,
    known: Option<u64>,
) -> Result<InstallationToken, Unminted> {
    pollster::block_on(minted(
        scripted,
        (API, installation, known),
        ("herald", &jwt_of()),
    ))
}

#[test]
fn an_app_asserts_itself_with_an_rs256_jwt_issued_a_minute_back_for_nine_minutes() {
    let now: Timestamp = "2026-11-16T12:00:00Z".parse().unwrap();
    let signed = |issuer: &str, key: &str| {
        pollster::block_on(asserted(
            &FakeSigner,
            ("JWT", issuer, &rsa_key(key, 1)),
            now,
        ))
    };
    let jwt = signed("Iv23liABCDEF", "KEY").unwrap();
    assert_eq!(jwt.name(), Some("JWT"));
    let parts: Vec<&str> = jwt.expose().split('.').collect();
    let [header, claims, signature] = parts[..] else {
        panic!("a JWT of {} parts", parts.len());
    };
    assert_eq!(
        decode_base64url(header).unwrap(),
        br#"{"alg":"RS256","typ":"JWT"}"#
    );
    let claims: Value = serde_json::from_slice(&decode_base64url(claims).unwrap()).unwrap();
    assert_eq!(
        claims,
        json!({
            "iat": now.as_second() - 60,
            "exp": now.as_second() + 540,
            "iss": "Iv23liABCDEF",
        })
    );
    assert_ne!(decode_base64url(signature).unwrap(), [] as [u8; 0]);
    let refused = signed("Iv23liABCDEF", "BAD").unwrap_err();
    assert!(refused.contains("BAD"), "{refused}");
    assert_eq!(signed("", "KEY").unwrap_err(), UNASSERTED);
    let unread = pollster::block_on(asserted(
        &FakeSigner,
        ("JWT", "7", &Secret::named("ODD", "no key")),
        now,
    ))
    .unwrap_err();
    assert!(unread.contains("ODD"), "{unread}");
}

/// The JSON body `narrowed` is minted with.
fn body_of(narrowed: &Narrowed) -> Value {
    let scripted = ScriptedHttp::new(vec![answer(201, &token())]);
    pollster::block_on(minted_narrowed(
        &scripted,
        (API, Installation::Fixed(9), None),
        ("herald", &jwt_of()),
        narrowed,
    ))
    .unwrap()
    .unwrap_err();
    serde_json::from_slice(&scripted.requests()[0].body).unwrap()
}

/// The repositories `names` of the owner `o`, as GitHub's answer names those a
/// token reaches.
fn reaching(names: &[&str]) -> Value {
    names
        .iter()
        .map(|name| json!({ "id": 1, "name": name, "full_name": format!("o/{name}") }))
        .collect()
}

#[test]
fn an_owner_s_installation_is_looked_up_as_an_organization_then_a_user_and_minted() {
    let scripted = ScriptedHttp::new(vec![
        answer(404, &json!({})),
        answer(200, &json!({ "id": 42 })),
        answer(201, &token()),
    ]);
    let minted = mint(&scripted, Installation::Owner("wessel"), None).unwrap();
    assert_eq!(minted.token.expose(), "ghs_minted");
    assert_eq!(minted.token.name(), Some("herald"));
    assert_eq!(minted.installation, 42);
    assert_eq!(
        minted.expires,
        "2026-11-16T13:00:00Z".parse::<Timestamp>().unwrap()
    );
    let asked: Vec<String> = scripted.asked().into_iter().map(|(url, _)| url).collect();
    assert_eq!(
        asked,
        [
            format!("{API}/orgs/wessel/installation"),
            format!("{API}/users/wessel/installation"),
            format!("{API}/app/installations/42/access_tokens"),
        ]
    );
    let requests = scripted.requests();
    assert_eq!(requests[2].method, Method::Post);
    assert!(requests.iter().all(|request| {
        request.headers.iter().any(|(name, value)| {
            name == "Authorization"
                && value.expose().split_once(' ') == Some(("Bearer", "header.claims.signature"))
        })
    }));
}

#[test]
fn a_known_or_named_installation_is_minted_at_once_and_a_repository_s_looked_up() {
    let scripted = ScriptedHttp::new(vec![answer(201, &token())]);
    assert_eq!(
        mint(&scripted, Installation::Owner("o"), Some(7))
            .unwrap()
            .installation,
        7
    );
    let scripted = ScriptedHttp::new(vec![answer(201, &token())]);
    assert_eq!(
        mint(&scripted, Installation::Fixed(9), None)
            .unwrap()
            .installation,
        9
    );
    assert_eq!(
        scripted.asked()[0].0,
        format!("{API}/app/installations/9/access_tokens")
    );
    let scripted = ScriptedHttp::new(vec![
        answer(200, &json!({ "id": 3 })),
        answer(201, &token()),
    ]);
    mint(&scripted, Installation::Repository("cli/cli"), None).unwrap();
    assert_eq!(
        scripted.asked()[0].0,
        format!("{API}/repos/cli/cli/installation")
    );
}

#[test]
fn an_app_installed_nowhere_or_refused_mints_nothing_and_says_why() {
    let scripted = ScriptedHttp::new(vec![answer(404, &json!({})), answer(404, &json!({}))]);
    assert_eq!(
        mint(&scripted, Installation::Owner("o"), None),
        Err(Unminted::unreadable(&SourceError::Unreadable {
            what: INSTALLATION,
            reason: "the App is not installed there; install it on the owner or the repository"
                .to_owned(),
        }))
    );
    let scripted = ScriptedHttp::new(vec![answer(401, &json!({}))]);
    assert_eq!(
        mint(&scripted, Installation::Repository("o/r"), None),
        Err(Unminted::unreadable(&SourceError::Answered {
            what: INSTALLATION,
            status: 401
        }))
    );
    let malformed = |what| {
        Err(Unminted::unreadable(&SourceError::Unreadable {
            what,
            reason: "the forge's answer is not the JSON it should be".to_owned(),
        }))
    };
    let scripted = ScriptedHttp::new(vec![answer(200, &json!({ "id": "x" }))]);
    assert_eq!(
        mint(&scripted, Installation::Repository("o/r"), None),
        malformed(INSTALLATION)
    );
    let scripted = ScriptedHttp::new(vec![answer(403, &json!({}))]);
    assert_eq!(
        mint(&scripted, Installation::Fixed(1), None),
        Err(Unminted::unreadable(&SourceError::Answered {
            what: MINTED,
            status: 403
        }))
    );
    let scripted = ScriptedHttp::new(vec![answer(201, &json!({ "token": "t" }))]);
    assert_eq!(
        mint(&scripted, Installation::Fixed(1), None),
        malformed(MINTED)
    );
    let scripted = ScriptedHttp::new(Vec::new());
    assert_eq!(
        mint(&scripted, Installation::Fixed(1), None),
        Err(Unminted::Unreachable(
            unscripted("https://api.github.com/app/installations/1/access_tokens").to_string()
        ))
    );
    let scripted = ScriptedHttp::new(Vec::new());
    assert_eq!(
        mint(&scripted, Installation::Owner("o"), None),
        Err(Unminted::Unreachable(
            unscripted("https://api.github.com/orgs/o/installation").to_string()
        ))
    );
    assert_eq!(Unminted::Unreachable("down".to_owned()).to_string(), "down");
    assert_eq!(Unminted::Unreadable("odd".to_owned()).to_string(), "odd");
}

fn narrowed_token(permissions: &Value, repositories: &Value) -> Value {
    let mut answer = token();
    answer["permissions"] = permissions.clone();
    answer["repositories"] = repositories.clone();
    answer
}

/// What a narrowed mint answered `answered` minted, or why not.
type Narrowing = Result<Result<InstallationToken, Wide>, Unminted>;

fn mint_narrowed(answered: &Value) -> (ScriptedHttp, Narrowing) {
    let scripted = ScriptedHttp::new(vec![answer(201, answered)]);
    let minted = pollster::block_on(minted_narrowed(
        &scripted,
        (API, Installation::Fixed(9), None),
        ("herald", &jwt_of()),
        &rerunning("r"),
    ));
    (scripted, minted)
}

#[test]
fn a_narrowed_token_names_its_permissions_and_repositories_and_a_whole_one_sends_no_body() {
    let narrowed = rerunning("r");
    assert_eq!(
        body_of(&narrowed),
        json!({ "permissions": { "actions": "write" }, "repositories": ["r"] })
    );
    let (scripted, held) = mint_narrowed(&narrowed_token(
        &json!({ "actions": "write", "metadata": "read" }),
        &reaching(&["r"]),
    ));
    assert_eq!(held.unwrap().unwrap().installation, 9);
    let request = &scripted.requests()[0];
    assert_eq!(
        serde_json::from_slice::<Value>(&request.body).unwrap(),
        body_of(&narrowed)
    );
    assert!(
        request.headers.iter().any(|(name, value)| {
            name == "Content-Type" && value.expose().as_str() == media::JSON
        })
    );
    let scripted = ScriptedHttp::new(vec![answer(201, &token())]);
    mint(&scripted, Installation::Fixed(9), None).unwrap();
    assert_eq!(scripted.requests()[0].body, b"");
}

#[test]
fn a_narrowed_token_holding_more_than_re_running_on_the_one_repository_is_refused() {
    let one = reaching(&["r"]);
    let actions = json!({ "actions": "write" });
    assert!(matches!(
        mint_narrowed(&narrowed_token(&actions, &one)).1,
        Ok(Ok(_))
    ));
    for (permissions, repositories) in [
        (
            json!({ "actions": "write", "contents": "write" }),
            one.clone(),
        ),
        (
            json!({ "actions": "write", "metadata": "write" }),
            one.clone(),
        ),
        (json!({ "actions": "read" }), one.clone()),
        (json!({ "metadata": "read" }), one.clone()),
        (json!({}), one.clone()),
        (actions.clone(), reaching(&["r", "s"])),
        (actions.clone(), reaching(&["s"])),
        (actions.clone(), reaching(&["R"])),
        (actions.clone(), reaching(&["r", "r"])),
        (actions.clone(), json!([])),
    ] {
        let (scripted, refused) = mint_narrowed(&narrowed_token(&permissions, &repositories));
        assert!(
            matches!(refused, Ok(Err(ref wide @ Wide(ref token, _))) if token.expose() == "ghs_minted" && wide.to_string().contains("holds other than actions: write") && !format!("{wide:?}").contains("ghs_minted")),
            "{permissions} {repositories}: {refused:?}"
        );
        assert_eq!(scripted.requests().len(), 1);
    }
    let (_, unnamed) = mint_narrowed(&token());
    assert!(matches!(unnamed, Ok(Err(_))));
}

#[test]
fn a_token_is_revoked_with_itself_and_a_failed_revocation_is_said() {
    for (status, revoked_now) in [(204, true), (500, false)] {
        let wide = Wide(
            Secret::named("github_apps.rerun", "ghs_minted"),
            RERUN_PERMISSIONS.permissions,
        );
        let scripted = ScriptedHttp::new(vec![answer(status, &json!({}))]);
        let answered = pollster::block_on(wide.revoked(&scripted, API));
        assert_eq!(answered.is_ok(), revoked_now, "{status}: {answered:?}");
        let requests = scripted.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, Method::Delete);
        assert_eq!(
            requests[0].url.expose().as_str(),
            format!("{API}/installation/token")
        );
        let bearer: Vec<String> = requests[0]
            .headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("authorization"))
            .map(|(_, value)| value.expose().to_string())
            .collect();
        assert_eq!(bearer, ["Bearer ghs_minted"]);
    }
}

#[test]
fn an_installation_s_app_is_named_by_its_lookup_or_asked_for_by_its_id() {
    let scripted = ScriptedHttp::new(vec![
        answer(200, &json!({ "id": 3, "app_id": 30 })),
        answer(201, &token()),
    ]);
    let minted = mint(&scripted, Installation::Repository("o/r"), None).unwrap();
    assert_eq!((minted.installation, minted.app), (3, Some(30)));
    let scripted = ScriptedHttp::new(vec![answer(201, &token())]);
    assert_eq!(
        mint(&scripted, Installation::Fixed(9), None).unwrap().app,
        None
    );
    let scripted = ScriptedHttp::new(vec![
        answer(200, &json!({ "id": 9, "app_id": 90 })),
        answer(200, &json!({ "id": 9 })),
        answer(404, &json!({})),
    ]);
    let erased = &scripted as &dyn DynHttp;
    let app = |id| pollster::block_on(app_of(&erased, (&format!("{API}/"), id), &jwt_of()));
    assert_eq!(app(9), Ok(90));
    assert!(matches!(app(9), Err(Unminted::Unreadable(ref reason)) if reason.contains("no App")));
    assert!(app(9).is_err());
    assert_eq!(scripted.asked()[0].0, format!("{API}/app/installations/9"));
}

#[test]
fn an_app_lookup_or_a_revocation_that_reaches_nothing_or_reads_nothing_says_so() {
    let unreached = ScriptedHttp::new(Vec::new());
    let erased = &unreached as &dyn DynHttp;
    assert_eq!(
        pollster::block_on(app_of(&erased, (API, 9), &jwt_of())),
        Err(Unminted::Unreachable(
            unscripted("https://api.github.com/app/installations/9").to_string()
        ))
    );
    let token = Secret::named("github_apps.rerun", "ghs_minted");
    assert_eq!(
        pollster::block_on(revoked(&unreached, API, &token)),
        Err(Unminted::Unreachable(
            unscripted("https://api.github.com/installation/token").to_string()
        ))
    );
    let unread = ScriptedHttp::new(vec![answer(200, &json!({ "id": 9, "app_id": "x" }))]);
    let erased = &unread as &dyn DynHttp;
    let refused = pollster::block_on(app_of(&erased, (API, 9), &jwt_of())).unwrap_err();
    assert!(
        matches!(&refused, Unminted::Unreadable(reason) if !reason.contains("no App")),
        "{refused:?}"
    );
}

#[test]
fn a_hand_off_s_token_holds_contents_and_pull_requests_write_on_the_one_repository_alone() {
    let narrowed = handing_off("r");
    assert_eq!(
        body_of(&narrowed),
        json!({ "permissions": { "contents": "write", "pull_requests": "write" }, "repositories": ["r"] })
    );
    let one = reaching(&["r"]);
    let both = json!({ "contents": "write", "pull_requests": "write", "metadata": "read" });
    let held = |permissions: &Value, repositories: &Value| {
        let scripted = ScriptedHttp::new(vec![answer(
            201,
            &narrowed_token(permissions, repositories),
        )]);
        pollster::block_on(minted_narrowed(
            &scripted,
            (API, Installation::Fixed(9), None),
            ("herald", &jwt_of()),
            &narrowed,
        ))
    };
    assert!(matches!(held(&both, &one), Ok(Ok(_))));
    for (permissions, repositories) in [
        (json!({ "contents": "write" }), one.clone()),
        (json!({ "pull_requests": "write" }), one.clone()),
        (
            json!({ "contents": "write", "pull_requests": "read" }),
            one.clone(),
        ),
        (
            json!({ "contents": "write", "pull_requests": "write", "actions": "write" }),
            one.clone(),
        ),
        (both.clone(), reaching(&["s"])),
    ] {
        let refused = held(&permissions, &repositories);
        assert!(
            matches!(refused, Ok(Err(ref wide)) if wide.to_string().contains("holds other than contents: write and pull_requests: write")),
            "{permissions} {repositories}: {refused:?}"
        );
    }
}

#[test]
fn an_import_s_token_holds_secrets_write_and_hooks_read_on_the_one_repository_and_is_dropped() {
    let narrowed = storing("r");
    assert_eq!(
        body_of(&narrowed),
        json!({ "permissions": { "secrets": "write", "repository_hooks": "read", "metadata": "read" }, "repositories": ["r"] })
    );
    let one = reaching(&["r"]);
    let asked = json!({ "secrets": "write", "repository_hooks": "read", "metadata": "read" });
    let held = |permissions: &Value| {
        let scripted = ScriptedHttp::new(vec![answer(201, &narrowed_token(permissions, &one))]);
        pollster::block_on(minted_narrowed(
            &scripted,
            (API, Installation::Fixed(9), None),
            ("herald", &jwt_of()),
            &narrowed,
        ))
    };
    assert!(matches!(held(&asked), Ok(Ok(_))));
    for permissions in [
        json!({ "secrets": "write", "metadata": "read" }),
        json!({ "secrets": "write", "repository_hooks": "write", "metadata": "read" }),
        json!({ "secrets": "write", "repository_hooks": "read", "metadata": "read", "contents": "read" }),
    ] {
        assert!(matches!(held(&permissions), Ok(Err(_))), "{permissions}");
    }
    let scripted = ScriptedHttp::new(vec![answer(204, &json!({}))]);
    let token = Secret::named("github_apps.import", "ghs_minted");
    assert_eq!(pollster::block_on(dropped(&scripted, API, &token)), Ok(()));
    assert_eq!(scripted.requests()[0].method, Method::Delete);
}

#[test]
fn the_variables_store_s_token_holds_variables_write_on_the_one_repository_alone() {
    let narrowed = keeping_variables("r");
    assert_eq!(
        body_of(&narrowed),
        json!({ "permissions": { "actions_variables": "write" }, "repositories": ["r"] })
    );
    assert_eq!(VARIABLES_PERMISSIONS.titled, "Variables: write");
    let held = |permissions: &Value, repositories: &Value| {
        let scripted = ScriptedHttp::new(vec![answer(
            201,
            &narrowed_token(permissions, repositories),
        )]);
        pollster::block_on(minted_narrowed(
            &scripted,
            (API, Installation::Fixed(9), None),
            ("herald", &jwt_of()),
            &narrowed,
        ))
    };
    let one = reaching(&["r"]);
    assert!(matches!(
        held(
            &json!({ "actions_variables": "write", "metadata": "read" }),
            &one
        ),
        Ok(Ok(_))
    ));
    for (permissions, repositories) in [
        (json!({ "actions_variables": "read" }), one.clone()),
        (
            json!({ "actions_variables": "write", "secrets": "write" }),
            one.clone(),
        ),
        (
            json!({ "actions_variables": "write" }),
            reaching(&["r", "s"]),
        ),
    ] {
        let refused = held(&permissions, &repositories);
        assert!(
            matches!(refused, Ok(Err(ref wide)) if wide.to_string().contains("holds other than actions_variables: write")),
            "{permissions} {repositories}: {refused:?}"
        );
    }
}

const GITHUB_REPOSITORY_PERMISSIONS: [&str; 34] = [
    "actions",
    "actions_variables",
    "administration",
    "agent_secrets",
    "agent_variables",
    "artifact_metadata",
    "attestations",
    "checks",
    "code_quality",
    "codespaces",
    "codespaces_lifecycle_admin",
    "codespaces_metadata",
    "codespaces_secrets",
    "contents",
    "copilot_agent_settings",
    "dependabot_secrets",
    "deployments",
    "environments",
    "installation_repositories",
    "issues",
    "metadata",
    "pages",
    "pull_requests",
    "repository_advisories",
    "repository_creation",
    "repository_custom_properties",
    "repository_hooks",
    "rulesets",
    "secret_scanning_alerts",
    "secrets",
    "security_events",
    "statuses",
    "vulnerability_alerts",
    "workflows",
];

#[test]
fn each_permission_a_token_is_minted_with_is_named_as_github_names_it_for_an_app() {
    let minted: [(Permissions, &[(&str, &str)]); 7] = [
        (RERUN_PERMISSIONS.permissions, &[("actions", "write")]),
        (
            HAND_OFF_PERMISSIONS.permissions,
            &[("contents", "write"), ("pull_requests", "write")],
        ),
        (
            UPDATE_PERMISSIONS.permissions,
            &[("contents", "write"), ("pull_requests", "write")],
        ),
        (MERGE_PERMISSIONS.permissions, &[("contents", "write")]),
        (
            VARIABLES_PERMISSIONS.permissions,
            &[("actions_variables", "write")],
        ),
        (
            STORE_PERMISSIONS,
            &[
                ("secrets", "write"),
                ("repository_hooks", "read"),
                ("metadata", "read"),
            ],
        ),
        (&[METADATA_PERMISSION], &[("metadata", "read")]),
    ];
    for (permissions, named) in minted {
        assert_eq!(permissions, named);
        for (permission, level) in permissions {
            assert!(
                GITHUB_REPOSITORY_PERMISSIONS.contains(permission),
                "{permission}"
            );
            assert!(["read", "write"].contains(level), "{permission}: {level}");
        }
    }
    assert!(!GITHUB_REPOSITORY_PERMISSIONS.contains(&"variables"));
}

#[test]
fn an_enterprise_s_installation_named_by_its_id_names_its_app() {
    let account = json!({ "id": 1, "slug": "acme", "name": "Acme" });
    let scripted = ScriptedHttp::new(vec![answer(
        200,
        &json!({ "id": 9, "app_id": 90, "account": account, "target_type": "Enterprise" }),
    )]);
    let app = pollster::block_on(app_of(&scripted, (API, 9), &jwt_of()));
    assert_eq!(app, Ok(90));
}

#[test]
fn a_request_goes_to_the_api_as_a_client_reaches_it_as_herald_and_reads_as_much_as_it_parses() {
    for (api, reached) in [
        ("https://ghe.example/api/v3/", "https://ghe.example/api/v3"),
        ("http://127.0.0.1:3000", "http://127.0.0.1:3000"),
        (
            "https://g\u{ef}t.example/api/v3",
            "https://xn--gt-tja.example/api/v3",
        ),
    ] {
        let scripted = ScriptedHttp::new(vec![answer(201, &token())]);
        pollster::block_on(minted(
            &scripted,
            (api, Installation::Fixed(9), None),
            ("herald", &jwt_of()),
        ))
        .unwrap();
        let request = &scripted.requests()[0];
        assert_eq!(
            request.url.expose().as_str(),
            format!("{reached}/app/installations/9/access_tokens")
        );
        assert_eq!(request.most, Some(PARSE_LIMIT));
        let agent = request.headers.get("User-Agent").unwrap();
        assert_eq!(agent.expose().as_str(), USER_AGENT);
    }
}

#[test]
fn what_is_never_asked_of_github_says_why() {
    let nothing = ScriptedHttp::new(Vec::new());
    let mint = |api: &str, id| {
        pollster::block_on(minted(
            &nothing,
            (api, Installation::Fixed(id), None),
            ("herald", &jwt_of()),
        ))
        .unwrap_err()
        .to_string()
    };
    assert_eq!(
        mint(API, u64::MAX),
        "the App's installation token could not be read: it names nothing the forge has; check the names and ids the config gives"
    );
    assert_eq!(
        mint("https://user@ghe.example/api/v3", 9),
        "the App's installation token could not be read: the API's address is not a web address that names no user, no query and no fragment"
    );
    let unnamed = pollster::block_on(installation_id(
        &nothing,
        (API, Installation::Repository("o"), None),
        &jwt_of(),
    ));
    assert_eq!(
        unnamed.unwrap_err().to_string(),
        "the App's installation could not be read: it names nothing the forge has; check the names and ids the config gives"
    );
    assert_eq!(nothing.requests().len(), 0);
}

#[test]
fn an_answer_longer_than_herald_parses_and_one_of_no_token_are_refused() {
    let mint = |answered: Response| {
        let scripted = ScriptedHttp::new(vec![answered]);
        mint(&scripted, Installation::Fixed(1), None).unwrap_err()
    };
    let long = Response {
        most: PARSE_LIMIT,
        body: None,
        ..answer(201, &token())
    };
    assert_eq!(
        mint(long),
        Unminted::unreadable(&SourceError::TooLarge {
            what: MINTED,
            limit: PARSE_LIMIT,
        })
    );
    let mut empty = token();
    empty["token"] = json!("");
    assert_eq!(
        mint(answer(201, &empty)).to_string(),
        "the App's installation token could not be read: the forge answered with no token a header can carry"
    );
}
