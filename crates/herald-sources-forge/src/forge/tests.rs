use super::*;

#[test]
fn each_forge_signs_under_its_own_scheme() {
    assert_eq!(
        [Forge::GitHub, Forge::GitLab, Forge::Forgejo].map(|forge| forge.scheme().name()),
        ["github", "gitlab", "forgejo_gitea"]
    );
}

#[test]
fn each_forge_is_named_as_a_source_s_kind_writes_it() {
    assert_eq!(Forge::ALL.map(Forge::kind), ["github", "gitlab", "forgejo"]);
}

#[test]
fn a_forge_s_repositories_are_named_on_its_api_s_host_without_github_s_api_label() {
    for (forge, api, host) in [
        (Forge::GitHub, "https://api.github.com", "github.com"),
        (Forge::GitHub, "https://api.acme.ghe.com", "acme.ghe.com"),
        (
            Forge::GitHub,
            "https://ghe.example:8443/api/v3",
            "ghe.example:8443",
        ),
        (Forge::GitLab, "https://gitlab.com/api/v4", "gitlab.com"),
        (
            Forge::Forgejo,
            "https://api.forge.example/api/v1",
            "api.forge.example",
        ),
    ] {
        assert_eq!(host_of(forge, api), host, "{api}");
    }
    assert_eq!(host_of(Forge::GitLab, "not a url"), "");
    let origin = Origin::new(Forge::GitHub, &crate::SourceOptions::default(), "cli/cli");
    assert_eq!(origin.host(), "github.com");
}

#[test]
fn each_forge_takes_a_repository_in_its_shape_and_an_api_at_a_web_address() {
    let options = |repository: &str, api: Option<&str>| crate::SourceOptions {
        repository: Some(repository.to_owned()),
        api: api.map(ToOwned::to_owned),
        ..crate::SourceOptions::default()
    };
    for forge in Forge::ALL {
        assert_eq!(
            options("nightworksio/herald", Some("https://forge.example/api/v1")).check(forge),
            Ok(())
        );
        assert_eq!(
            options("a/b", Some("http://forge.internal/api/v1")).check(forge),
            Ok(())
        );
        for api in [
            "ftp://forge.example",
            "HTTPS://forge.example",
            "https://user:pw@forge.example",
            "https://forge.example?a=b",
            "https://forge.example#a",
        ] {
            assert_eq!(
                options("a/b", Some(api)).check(forge),
                Err(format!(
                    "{} is not a web address; give the API's base URL, such as https://forge.example/api/v1",
                    herald_core::quoted_url(api)
                ))
            );
        }
    }
    assert_eq!(options("group/sub/name", None).check(Forge::GitLab), Ok(()));
    assert!(
        options("group/sub/name", None)
            .check(Forge::GitHub)
            .is_err()
    );
    for (forge, shape) in [
        (Forge::GitHub, "owner/name"),
        (
            Forge::GitLab,
            "the project's full path, such as group/subgroup/name",
        ),
        (Forge::Forgejo, "owner/name"),
    ] {
        assert_eq!(
            options("a/../b", None).check(forge),
            Err(format!(
                "\"a/../b\" is not a repository; give it as {shape}, of letters, digits, '.', '_' and '-'"
            ))
        );
    }
}

#[test]
fn a_tags_listing_carries_the_token_as_its_forge_reads_it() {
    use lunarlight_secret::{Secret, SecretText};

    let run = Token::Run(Secret::named("CI_JOB_TOKEN", "hunter2"));
    let named = Token::Named(Secret::named("TOKEN", "hunter2"));
    let carried = |forge, token: &Token, name: &str| {
        let origin = Origin::new(forge, &SourceOptions::default(), "o/r");
        let request = origin.tags_request(None, Some(token)).unwrap();
        request.headers.get(name).map(SecretText::redacted)
    };
    for (forge, token, name, value) in [
        (Forge::GitLab, &run, "JOB-TOKEN", "[REDACTED:CI_JOB_TOKEN]"),
        (
            Forge::GitLab,
            &named,
            "Authorization",
            "Bearer [REDACTED:TOKEN]",
        ),
        (
            Forge::Forgejo,
            &run,
            "Authorization",
            "token [REDACTED:CI_JOB_TOKEN]",
        ),
        (
            Forge::GitHub,
            &run,
            "Authorization",
            "Bearer [REDACTED:CI_JOB_TOKEN]",
        ),
    ] {
        assert_eq!(carried(forge, token, name).as_deref(), Some(value));
    }
}
