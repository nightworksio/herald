use std::sync::Arc;

use herald_kinds::{UNVIEWED, Viewer, Viewing};
use lunarlight_signin::Provider;

use super::*;

fn viewer(forge: Forge, api: Option<&str>, web: Option<&str>) -> Arc<dyn Viewer> {
    let source = ForgeSource {
        forge,
        options: options(api),
        names: None,
        fitted: None,
    };
    source
        .viewer(&Viewing {
            client_id: "Iv23liStatus",
            web,
        })
        .unwrap()
}

const CALLBACK: &str = "https://herald.example/status/signed-in";

/// `provider`, as its `Debug` shows it.
fn shown(provider: Result<Provider, Unpolled>) -> String {
    format!("{:?}", provider.unwrap())
}

#[test]
fn a_viewer_is_signed_in_at_the_forge_s_own_pages_as_the_client_the_config_names() {
    let github = viewer(Forge::GitHub, None, None);
    assert_eq!(github.host(), "github.com");
    assert_eq!(github.api(), "https://api.github.com");
    let provider = shown(github.provider(CALLBACK, None));
    for held in [
        "Iv23liStatus",
        "\"https://github.com/login/oauth/authorize\"",
        "\"https://github.com/login/oauth/access_token\"",
        "\"https://github.com/login/device/code\"",
        CALLBACK,
        "scope: None",
        "rules: None",
    ] {
        assert!(provider.contains(held), "{held}: {provider}");
    }
    let signing = github.signing().unwrap();
    assert_eq!(
        (signing.least, signing.scopes.is_empty()),
        (Permission::Admin, true)
    );
    let secret = Secret::named("HERALD_STATUS_SECRET", "client-secret-value");
    let held = shown(github.provider(CALLBACK, Some(secret)));
    assert!(!held.contains("client-secret-value"), "{held}");
    assert_ne!(held, provider);
    let enterprise = viewer(Forge::GitHub, Some("https://ghe.example/api/v3"), None);
    assert_eq!(enterprise.host(), "ghe.example");
    assert_eq!(enterprise.api(), "https://ghe.example/api/v3");
    let provider = shown(enterprise.provider(CALLBACK, None));
    assert!(
        provider.contains("\"https://ghe.example/login/oauth/authorize\""),
        "{provider}"
    );
    let gitlab = viewer(
        Forge::GitLab,
        Some("https://gitlab.example/api/v4"),
        Some("https://sso.gitlab.example/"),
    );
    assert_eq!(gitlab.host(), "gitlab.example");
    let provider = shown(gitlab.provider(CALLBACK, None));
    for held in [
        "\"https://sso.gitlab.example/oauth/authorize\"",
        "\"https://sso.gitlab.example/oauth/token\"",
        "\"https://sso.gitlab.example/oauth/authorize_device\"",
        "scope: Some(\"read_api\")",
    ] {
        assert!(provider.contains(held), "{held}: {provider}");
    }
}

#[test]
fn a_viewer_is_signed_in_only_through_github_or_gitlab_with_a_client_id() {
    let source = |forge: Forge, client_id: &'static str| {
        ForgeSource {
            forge,
            options: SourceOptions::default(),
            names: None,
            fitted: None,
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
    assert!(unsigned.provider(CALLBACK, None).is_err());
    let plain = viewer(Forge::GitHub, None, Some("http://github.example"));
    assert!(plain.provider(CALLBACK, None).is_err());
}

#[test]
fn a_viewer_administers_a_repository_where_they_hold_admin_and_not_one_the_forge_finds_none_of() {
    let token = OperatorToken::new("viewer-value");
    for (forge, api, repository, url) in [
        (
            Forge::GitHub,
            None,
            "o/r",
            "https://api.github.com/repos/o/r",
        ),
        (
            Forge::GitLab,
            Some("https://gitlab.example/api/v4"),
            "g/p",
            "https://gitlab.example/api/v4/projects/g%2Fp",
        ),
    ] {
        let admin = match forge {
            Forge::GitLab => json!({ "permissions": { "project_access": { "access_level": 50 } } }),
            Forge::GitHub | Forge::Forgejo => json!({ "permissions": { "admin": true } }),
        };
        let push = match forge {
            Forge::GitLab => json!({ "permissions": { "project_access": { "access_level": 30 } } }),
            Forge::GitHub | Forge::Forgejo => json!({ "permissions": { "push": true } }),
        };
        let viewer = viewer(forge, api, None);
        let http = ScriptedHttp::new(vec![
            ok(&admin),
            ok(&push),
            answer(404, &json!({ "message": "Not Found" })),
            answer(403, &json!({ "message": "Forbidden" })),
            answer(500, &json!({})),
            ok(&json!("not a repository")),
        ]);
        let administers = || pollster::block_on(viewer.administers(&http, &token, repository));
        assert_eq!(administers(), Ok(true));
        assert_eq!(administers(), Ok(false));
        assert_eq!(administers(), Ok(false));
        assert!(administers().is_err());
        assert!(administers().is_err());
        assert!(administers().is_err());
        let requests = http.requests();
        assert_eq!(requests[0].url.expose().as_str(), url);
        assert!(bearer(&requests[0]).is_some_and(|value| value.ends_with(" viewer-value")));
    }
}

#[test]
fn a_press_still_reads_a_repository_the_forge_finds_none_of_as_a_failed_read() {
    let token = OperatorToken::new("viewer-value");
    let http = ScriptedHttp::new(vec![answer(404, &json!({ "message": "Not Found" }))]);
    let rerunner = github();
    let granted = rerunner.granted(&http, &token, ("o/r", Permission::Write));
    assert!(pollster::block_on(granted).is_err());
}

#[test]
fn a_gitlab_job_counts_only_the_retried_jobs_of_its_own_name() {
    let found =
        json!({ "name": "test", "status": "failed", "pipeline": { "id": 7, "sha": "abc" } });
    let others = ok(&json!([
        { "id": 71, "status": "failed", "name": "lint", "retried": true },
        { "id": 72, "status": "failed", "name": "test" }
    ]));
    let http = ScriptedHttp::new(vec![ran(&found), others]);
    let run = pollster::block_on(gitlab().run(&http, ("g/p", &job("7", "70")))).unwrap();
    assert_eq!(run.reruns, 0);
}
