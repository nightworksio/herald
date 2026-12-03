use std::sync::Arc;

use herald_kinds::{Authorizing, Exchanging, UNVIEWED, Viewer, Viewing};

use super::*;

fn viewer(forge: Forge, api: Option<&str>, web: Option<&str>) -> Arc<dyn Viewer> {
    let source = ForgeSource {
        forge,
        options: options(api),
        names: None,
    };
    source
        .viewer(&Viewing {
            client_id: "Iv23liStatus",
            web,
        })
        .unwrap()
}

const ASKED: Authorizing<'static> = Authorizing {
    callback: "https://herald.example/herald/status/signed-in",
    state: "st&te",
    challenge: "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
};

#[test]
fn a_viewer_is_sent_to_the_forge_s_authorize_page_with_the_state_and_a_pkce_challenge() {
    let github = viewer(Forge::GitHub, None, None);
    assert_eq!(github.host(), "github.com");
    assert_eq!(github.api(), "https://api.github.com");
    assert_eq!(
        github.authorize(ASKED).unwrap(),
        "https://github.com/login/oauth/authorize?client_id=Iv23liStatus&redirect_uri=https%3A%2F%2Fherald.example%2Fherald%2Fstatus%2Fsigned-in&state=st%26te&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256"
    );
    let signing = github.signing().unwrap();
    assert_eq!(
        (signing.least, signing.scopes.is_empty()),
        (Permission::Admin, true)
    );
    let enterprise = viewer(Forge::GitHub, Some("https://ghe.example/api/v3"), None);
    assert_eq!(enterprise.host(), "ghe.example");
    assert_eq!(enterprise.api(), "https://ghe.example/api/v3");
    assert!(
        enterprise
            .authorize(ASKED)
            .unwrap()
            .starts_with("https://ghe.example/login/oauth/authorize?")
    );
    let gitlab = viewer(
        Forge::GitLab,
        Some("https://gitlab.example/api/v4"),
        Some("https://sso.gitlab.example/"),
    );
    assert_eq!(gitlab.host(), "gitlab.example");
    let asked = gitlab.authorize(ASKED).unwrap();
    assert!(
        asked.starts_with("https://sso.gitlab.example/oauth/authorize?client_id=Iv23liStatus&"),
        "{asked}"
    );
    assert!(
        asked.ends_with("&code_challenge_method=S256&scope=read_api&response_type=code"),
        "{asked}"
    );
}

#[test]
fn a_viewer_is_signed_in_only_through_github_or_gitlab_with_a_client_id() {
    let source = |forge: Forge, client_id: &'static str| {
        ForgeSource {
            forge,
            options: SourceOptions::default(),
            names: None,
        }
        .viewer(&Viewing {
            client_id,
            web: None,
        })
        .err()
    };
    assert_eq!(source(Forge::Forgejo, "Iv23liStatus"), Some(UNVIEWED));
    assert_eq!(
        source(Forge::GitHub, "Iv23 li"),
        Some(
            "[status] sign_in.client_id is no client id: letters, digits, '.', '_' and '-' alone, as the forge shows it"
        )
    );
    assert_eq!(source(Forge::GitLab, "Iv23liStatus"), None);
    let unsigned = ForgeRerunner {
        signing: Err(herald_kinds::UNSIGNED),
        ..github()
    };
    assert!(unsigned.authorize(ASKED).is_err());
    let secret = Secret::new("HERALD_STATUS_SECRET", "client-secret-value");
    let http = ScriptedHttp::new(Vec::new());
    let exchanging = Exchanging {
        code: "code",
        callback: ASKED.callback,
        verifier: "verifier",
        secret: &secret,
    };
    assert!(pollster::block_on(unsigned.exchanged(&http, exchanging)).is_err());
    assert_eq!(http.requests().len(), 0);
}

#[test]
fn a_code_is_exchanged_with_the_client_secret_and_the_verifier_for_the_viewer_s_token() {
    let secret = Secret::new("HERALD_STATUS_SECRET", "client-secret-value");
    for (forge, api, token_url) in [
        (
            Forge::GitHub,
            None,
            "https://github.com/login/oauth/access_token",
        ),
        (
            Forge::GitLab,
            Some("https://gitlab.example/api/v4"),
            "https://gitlab.example/oauth/token",
        ),
    ] {
        let viewer = viewer(forge, api, None);
        let http = ScriptedHttp::new(vec![
            ok(&json!({ "access_token": "viewer-value" })),
            ok(&json!({ "error": "bad_verification_code" })),
            ok(&json!({})),
            answer(500, &json!({})),
            ok(&json!([])),
        ]);
        let exchanging = Exchanging {
            code: "c&de",
            callback: ASKED.callback,
            verifier: "verifier-value",
            secret: &secret,
        };
        let token = pollster::block_on(viewer.exchanged(&http, exchanging)).unwrap();
        assert_eq!(token.sent().expose(), "viewer-value");
        let request = &http.requests()[0];
        assert_eq!(request.method, Method::Post);
        assert_eq!(request.url.redacted(), token_url);
        assert_eq!(
            String::from_utf8(request.body.clone()).unwrap(),
            "client_id=Iv23liStatus&client_secret=client-secret-value&code=c%26de&redirect_uri=https%3A%2F%2Fherald.example%2Fherald%2Fstatus%2Fsigned-in&code_verifier=verifier-value&grant_type=authorization_code"
        );
        let refused = |http: &ScriptedHttp| {
            pollster::block_on(viewer.exchanged(http, exchanging))
                .err()
                .map(Unpolled::into_reason)
                .unwrap_or_default()
        };
        assert_eq!(
            refused(&http),
            "the forge named no token for the code it sent back: bad_verification_code"
        );
        assert_eq!(
            refused(&http),
            "the forge named no token for the code it sent back"
        );
        assert_ne!(refused(&http), "");
        assert_ne!(refused(&http), "");
        assert_ne!(refused(&http), "");
    }
}
