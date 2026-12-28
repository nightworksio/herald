//! What a registry answers that is no listing, and whom each failure
//! names.

use super::*;

const REGISTRY: &str = "https://registry.example";

fn registry() -> Reached {
    Reached::naming(REGISTRY, None)
}

fn names(names: &[&str]) -> Response {
    answer(
        200,
        &serde_json::json!({ "repositories": names }).to_string(),
    )
}

fn challenged_with(challenge: &str) -> Response {
    Response {
        headers: Headers::received([("WWW-Authenticate", challenge)]),
        ..answer(401, "")
    }
}

fn failing(reached: &Reached, answers: Vec<Response>) -> Failure {
    pulled(reached, &ScriptedHttp::new(answers), &|_| true, 1).unwrap_err()
}

#[test]
fn an_origin_is_a_web_address_s_that_names_no_user() {
    assert_eq!(
        origin_of("HTTPS://Registry.example/v2/?a=b").as_deref(),
        Some(REGISTRY)
    );
    for none in [
        "https://me@registry.example",
        "ftp://registry.example",
        "registry.example",
    ] {
        assert_eq!(origin_of(none), None, "{none}");
    }
}

#[test]
fn a_credential_refused_or_wanting_is_named_at_the_token() {
    assert_eq!(
        failing(
            &Reached::naming(GHCR_URL, None),
            vec![
                challenged(),
                answer(200, r#"{"token":"anon"}"#),
                answer(403, "")
            ]
        ),
        Failure::answered(
            "token",
            403,
            "the registry answered 403 with the credential its challenge asked for; give a username and token that may read repository:acme/app:pull"
        )
    );
    assert_eq!(
        failing(&registry(), vec![challenged_with(r#"Basic realm="r""#)]),
        Failure::at(
            "token",
            "the registry asks for a username and password; give username and token"
        )
    );
}

#[test]
fn a_registry_that_names_a_tag_twice_is_named() {
    assert_eq!(
        failing(&registry(), vec![tags(&["1.0", "1.0"])]),
        Failure::at(
            "registry",
            "the registry listed a tag of acme/app twice; it does not page its tags by last"
        )
    );
}

#[test]
fn a_config_is_redirected_only_where_the_registry_redirects_it() {
    let mut reached = registry();
    reached.blobs = vec!["https://cdn.example".to_owned()];
    let undated = || manifest(&serde_json::json!({}));
    let failure = failing(
        &reached,
        vec![tags(&["1.0"]), undated(), redirect("https://cdn.example/a")],
    );
    assert_eq!((failure.key, failure.unreachable), ("blobs", true));
    let failure = failing(&reached, vec![tags(&["1.0"]), undated(), answer(500, "")]);
    assert_eq!((failure.key, failure.status), ("repository", Some(500)));
}

#[test]
fn a_repository_s_first_tag_is_asked_for_alone() {
    let reached = registry();
    let first = |response: Response| {
        let http = ScriptedHttp::new(vec![response]);
        let repository = Repository {
            reached: &reached,
            name: "acme/app",
        };
        let first = pollster::block_on(repository.session(&http).unwrap().first()).unwrap();
        assert_eq!(
            http.requests()[0].url.expose().as_str(),
            "https://registry.example/v2/acme/app/tags/list?n=1"
        );
        first
    };
    assert_eq!(first(tags(&["1.0", "2.0"])), Some(Some("1.0".to_owned())));
    assert_eq!(first(tags(&[])), Some(None));
    assert_eq!(first(answer(404, "")), None);
}

#[test]
fn a_tag_no_registry_takes_is_asked_for_nowhere() {
    let reached = registry();
    let http = ScriptedHttp::new(Vec::new());
    let repository = Repository {
        reached: &reached,
        name: "acme/app",
    };
    let mut session = repository.session(&http).unwrap();
    assert_eq!(
        pollster::block_on(session.dated("a b")).unwrap_err(),
        Failure::at(
            "repository",
            "an image's manifest could not be read: the tag is not one a registry takes"
        )
    );
    assert_eq!(http.requests().len(), 0);
}

#[test]
fn a_catalog_is_listed_to_the_most_it_may_name_each_once() {
    let listed = |most: usize, answers: Vec<Response>| {
        pollster::block_on(registry().catalog(&ScriptedHttp::new(answers), most))
    };
    let listing = listed(2, vec![names(&["acme/app", "Acme/App"])]).unwrap();
    assert_eq!(listing.entries(), ["acme/app"]);
    assert_eq!(listing.passed_over().names(), ["Acme/App"]);
    assert_eq!(
        listed(1, vec![names(&["a", "b"])]).unwrap_err(),
        NotListed::Over
    );
    assert_eq!(
        listed(2, vec![names(&["a", "a"])]).unwrap_err(),
        NotListed::Failed(Failure::at(
            "catalog",
            "the registry's catalog names a repository twice; it does not page its catalog by last"
        ))
    );
    for (status, answered) in [(404, answer(404, "")), (500, answer(500, ""))] {
        let NotListed::Failed(failure) = listed(2, vec![answered]).unwrap_err() else {
            panic!("a catalog not answered is a failure");
        };
        assert_eq!((failure.key, failure.status), ("catalog", Some(status)));
    }
}

#[test]
fn a_catalog_s_first_repository_is_asked_for_alone_and_is_none_where_it_is_not_listed() {
    let first = |response: Response| {
        let http = ScriptedHttp::new(vec![response]);
        let first = pollster::block_on(registry().first_catalogued(&http));
        assert_eq!(
            http.requests()[0].url.expose().as_str(),
            "https://registry.example/v2/_catalog?n=1"
        );
        first
    };
    assert_eq!(
        first(names(&["acme/app", "b"])),
        Some("acme/app".to_owned())
    );
    assert_eq!(first(names(&[])), None);
    assert_eq!(first(answer(404, "")), None);
    assert_eq!(first(answer(500, "")), None);
}
