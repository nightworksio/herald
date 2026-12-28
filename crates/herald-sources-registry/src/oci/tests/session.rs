use herald_kinds::{Probed, Unpolled};
use herald_testing::ScriptedHttp;
use herald_wire::oci::{Dated, Failure, Listed, Reached, Repository, Session};
use lunarlight_http::Method;

use super::*;

const HUB_CHALLENGE: &str = r#"Bearer realm="https://auth.docker.io/token",service="registry.docker.io",scope="repository:library/caddy:pull""#;

/// The scheme and credential of `request`'s `Authorization`, where it has
/// one.
fn credential(request: &Request) -> Option<(String, String)> {
    header(request, "Authorization")?
        .split_once(' ')
        .map(|(scheme, credential)| (scheme.to_owned(), credential.to_owned()))
}

fn challenged(challenge: &str) -> Response {
    with(answer(401, ""), "WWW-Authenticate", challenge)
}

fn hub(token: Option<Secret<String>>) -> Reached {
    let options = OciOptions {
        username: token.as_ref().map(|_| "me".to_owned()),
        ..of("https://registry-1.docker.io", "caddy")
    };
    reaching(&options, token)
}

fn reached(options: &OciOptions) -> Reached {
    reaching(options, None)
}

fn session<'a>(reached: &'a Reached, http: &'a ScriptedHttp) -> Session<'a> {
    Repository { reached, name: "x" }.session(http).unwrap()
}

fn sent(reached: &Reached, http: &ScriptedHttp) -> Result<Option<Listed>, Failure> {
    pollster::block_on(session(reached, http).listed())
}

#[test]
fn an_anonymous_bearer_challenge_is_answered_from_the_trusted_realm_and_asked_again() {
    let reached = hub(None);
    let http = ScriptedHttp::new(vec![
        challenged(HUB_CHALLENGE),
        answer(200, r#"{"token":"anon"}"#),
        answer(200, r#"{"tags":["1"]}"#),
        answer(200, &manifest("{}", Some("2025-01-01T00:00:00Z"))),
    ]);
    let repository = Repository {
        reached: &reached,
        name: "library/caddy",
    };
    let mut session = repository.session(&http).unwrap();
    let listed = pollster::block_on(session.listed()).unwrap().unwrap();
    assert_eq!(listed.tags, ["1"]);
    let dated = pollster::block_on(session.dated("1")).unwrap().unwrap();
    assert_eq!(dated.created, "2025-01-01T00:00:00Z".parse().ok());
    let requests = http.requests();
    assert_eq!(
        requests[1].url.expose().as_str(),
        "https://auth.docker.io/token?service=registry.docker.io&scope=repository%3Alibrary%2Fcaddy%3Apull"
    );
    assert_eq!(header(&requests[1], "Authorization"), None);
    assert_eq!(header(&requests[0], "Authorization"), None);
    assert_eq!(
        credential(&requests[2]),
        Some(("Bearer".to_owned(), "anon".to_owned()))
    );
    assert_eq!(
        credential(&requests[3]),
        Some(("Bearer".to_owned(), "anon".to_owned()))
    );
    assert_eq!(
        requests[2].url.expose().as_str(),
        "https://registry-1.docker.io/v2/library/caddy/tags/list?n=1000"
    );
    assert!(!requests[2].url.redacted().contains("anon"));
    assert!(!format!("{:?}", requests[2]).contains("anon"));
}

#[test]
fn a_bearer_challenge_takes_the_username_and_token_to_its_realm_and_the_session_s_scope_where_it_names_none()
 {
    let reached = reaching(
        &OciOptions {
            username: Some("me".to_owned()),
            token: Some(token()),
            ..of("https://registry.example", "acme/app")
        },
        Some(read_token()),
    );
    let http = ScriptedHttp::new(vec![
        challenged(r#"Bearer realm="https://registry.example/token?x=1""#),
        answer(200, r#"{"access_token":"issued"}"#),
        answer(200, "{}"),
    ]);
    assert!(sent(&reached, &http).is_ok());
    let requests = http.requests();
    assert_eq!(
        requests[1].url.expose().as_str(),
        "https://registry.example/token?x=1&scope=repository%3Ax%3Apull"
    );
    assert_eq!(
        header(&requests[1], "Authorization").as_deref(),
        Some(format!("Basic {}", herald_core::basic("me", "secret")).as_str())
    );
    assert_eq!(
        credential(&requests[2]),
        Some(("Bearer".to_owned(), "issued".to_owned()))
    );
    assert!(!format!("{:?}", requests[1]).contains(&herald_core::basic("me", "secret")));
}

#[test]
fn a_realm_neither_on_the_registry_nor_on_auth_s_origin_is_refused_at_auth() {
    let reached = reached(&of("https://registry.example", "acme/app"));
    for (realm, shown) in [
        (
            "https://evil.example/token?account=x",
            "https://evil.example",
        ),
        ("not a url", "an address that is not a web URL"),
        (
            "ftp://registry.example/t",
            "an address that is not a web URL",
        ),
        (
            "https://me:pw@registry.example/token",
            "an address that is not a web URL",
        ),
    ] {
        let http = ScriptedHttp::new(vec![challenged(&format!(r#"Bearer realm="{realm}""#))]);
        assert_eq!(
            sent(&reached, &http).unwrap_err(),
            Failure::at(
                "auth",
                format!(
                    "the registry sends its tokens from {shown}, which is neither its own origin nor auth's; set auth to that service's base URL where it is the registry's own"
                )
            )
        );
        assert_eq!(http.requests().len(), 1);
    }
    let trusting = reaching(
        &OciOptions {
            auth: Some("https://gitlab.example".to_owned()),
            ..of("https://registry.gitlab.example", "acme/app")
        },
        None,
    );
    let http = ScriptedHttp::new(vec![
        challenged(
            r#"Bearer realm="https://gitlab.example/jwt/auth",service="container_registry""#,
        ),
        answer(200, r#"{"token":"t"}"#),
        answer(200, "{}"),
    ]);
    assert!(sent(&trusting, &http).is_ok());
}

#[test]
fn a_token_service_refusing_or_failing_says_which_key_to_look_at() {
    let reached = hub(None);
    let refused = ScriptedHttp::new(vec![challenged(HUB_CHALLENGE), answer(401, "")]);
    assert_eq!(
        sent(&reached, &refused).unwrap_err(),
        Failure::answered(
            "token",
            401,
            "the token service at https://auth.docker.io answered 401; check username and token"
        )
    );
    let failing = ScriptedHttp::new(vec![challenged(HUB_CHALLENGE), answer(500, "")]);
    assert_eq!(sent(&reached, &failing).unwrap_err().key, "auth");
    let tokenless = ScriptedHttp::new(vec![challenged(HUB_CHALLENGE), answer(200, "{}")]);
    assert_eq!(
        sent(&reached, &tokenless).unwrap_err(),
        Failure::at(
            "auth",
            "the registry's token could not be read: the token service answered without a token"
        )
    );
    let silent = ScriptedHttp::new(vec![challenged(HUB_CHALLENGE)]);
    let failure = sent(&reached, &silent).unwrap_err();
    assert_eq!(failure.key, "auth");
    assert!(failure.unreachable);
}

#[test]
fn a_credential_refused_after_its_challenge_is_answered_says_to_give_one_that_reads() {
    let reached = hub(None);
    let http = ScriptedHttp::new(vec![
        challenged(HUB_CHALLENGE),
        answer(200, r#"{"token":"anon"}"#),
        answer(403, ""),
    ]);
    assert_eq!(
        sent(&reached, &http).unwrap_err(),
        Failure::answered(
            "token",
            403,
            "the registry answered 403 with the credential its challenge asked for; give a username and token that may read repository:x:pull"
        )
    );
}

#[test]
fn a_basic_challenge_takes_the_username_and_token_and_without_them_says_to_give_them() {
    let options = OciOptions {
        username: Some("me".to_owned()),
        token: Some(token()),
        ..of("https://registry.example", "acme/app")
    };
    let reached = reaching(&options, Some(read_token()));
    let http = ScriptedHttp::new(vec![
        challenged(r#"Basic realm="Registry""#),
        answer(200, "{}"),
    ]);
    assert!(sent(&reached, &http).is_ok());
    assert_eq!(
        header(&http.requests()[1], "Authorization").as_deref(),
        Some(format!("Basic {}", herald_core::basic("me", "secret")).as_str())
    );
    let anonymous = reaching(&of("https://registry.example", "acme/app"), None);
    let http = ScriptedHttp::new(vec![challenged(r#"Basic realm="Registry""#)]);
    assert_eq!(
        sent(&anonymous, &http).unwrap_err(),
        Failure::at(
            "token",
            "the registry asks for a username and password; give username and token"
        )
    );
}

#[test]
fn an_answer_without_a_challenge_herald_answers_is_read_as_the_registry_s() {
    let reached = hub(None);
    for unanswered in [
        answer(401, ""),
        challenged(r#"Digest realm="r""#),
        challenged("Bearer"),
        challenged("="),
    ] {
        let http = ScriptedHttp::new(vec![unanswered]);
        let failure = sent(&reached, &http).unwrap_err();
        assert_eq!((failure.key, failure.status), ("repository", Some(401)));
        assert_eq!(http.requests().len(), 1);
    }
    let http = ScriptedHttp::new(vec![answer(404, "")]);
    assert!(sent(&reached, &http).unwrap().is_none());
    let silent = ScriptedHttp::new(Vec::new());
    assert_eq!(
        sent(&reached, &silent).unwrap_err(),
        Failure::unreached(
            "registry",
            herald_testing::unscripted("https://registry-1.docker.io/v2/x/tags/list?n=1000")
        )
    );
}

#[test]
fn a_registry_at_no_address_or_a_credential_no_header_carries_is_asked_for_nothing() {
    let http = ScriptedHttp::new(Vec::new());
    let refused = |reached: &Reached, name: &str| {
        let failure = Repository { reached, name }.session(&http).err().unwrap();
        assert!(!failure.unreachable);
        failure.key
    };
    let mut reached = hub(None);
    assert_eq!(refused(&reached, "Acme/App"), "repository");
    reached.auth = Some("auth.docker.io".to_owned());
    assert_eq!(refused(&reached, "x"), "registry");
    "https://registry.example?a=b".clone_into(&mut reached.registry);
    assert_eq!(refused(&reached, "x"), "registry");
    let carrying = hub(Some(Secret::named("TOKEN", "a\nb")));
    assert_eq!(refused(&carrying, "x"), "token");
    assert_eq!(http.requests().len(), 0);
}

/// An image's config, and when it says the image was created.
const MADE: (&str, &str) = (
    r#"{"created":"2025-01-01T00:00:00Z"}"#,
    "2025-01-01T00:00:00Z",
);

/// What `reached` says of an image whose manifest it serves, `before`
/// asked, and whose config it answers with `answers`.
fn blob(
    reached: &Reached,
    before: Vec<Response>,
    answers: Vec<Response>,
) -> (Result<Dated, Failure>, Vec<Request>) {
    let served = vec![answer(200, &manifest(MADE.0, None))];
    let http = ScriptedHttp::new([before, served, answers].concat());
    let dated = pollster::block_on(session(reached, &http).dated("1"));
    (dated.map(Option::unwrap), http.requests())
}

fn redirect(location: &str) -> Response {
    with(answer(307, ""), "Location", location)
}

fn tokened() -> Vec<Response> {
    vec![
        challenged(HUB_CHALLENGE),
        answer(200, r#"{"token":"anon"}"#),
    ]
}

#[test]
fn a_blob_redirected_to_a_cdn_blobs_names_is_fetched_without_the_registry_s_credential() {
    let (dated, requests) = blob(
        &hub(None),
        tokened(),
        vec![
            redirect("https://production.cloudfront.docker.com/blobs/a?sig=s3cret"),
            answer(200, MADE.0),
        ],
    );
    assert_eq!(dated.unwrap().created, MADE.1.parse().ok());
    let followed = &requests[4];
    assert_eq!(followed.method, Method::Get);
    assert_eq!(
        followed.url.expose().as_str(),
        "https://production.cloudfront.docker.com/blobs/a?sig=s3cret"
    );
    assert!(!followed.url.redacted().contains("s3cret"));
    assert_eq!(header(followed, "Authorization"), None);
    assert!(header(followed, "User-Agent").is_some());
}

#[test]
fn a_blob_redirected_on_the_registry_is_asked_with_its_credential() {
    for location in ["/storage/a", "../../../../storage/a"] {
        let (dated, requests) = blob(
            &hub(None),
            tokened(),
            vec![redirect(location), answer(200, MADE.0)],
        );
        assert_eq!(dated.unwrap().created, MADE.1.parse().ok());
        assert_eq!(
            requests[4].url.expose().as_str(),
            "https://registry-1.docker.io/storage/a"
        );
        assert_eq!(
            credential(&requests[4]),
            Some(("Bearer".to_owned(), "anon".to_owned()))
        );
    }
}

#[test]
fn a_blob_redirected_elsewhere_is_not_followed_and_names_where() {
    let reached = reached(&of("https://registry.example", "acme/app"));
    let unparsed = "an address that is not a web URL";
    for (location, named) in [
        (
            "https://cdn.example/a?Signature=s3cret",
            "https://cdn.example",
        ),
        ("//cdn.example/a?Signature=s3cret", "https://cdn.example"),
        ("https://me:s3cret@cdn.example/a", unparsed),
    ] {
        let (dated, requests) = blob(&reached, Vec::new(), vec![redirect(location)]);
        let origin = dated.unwrap().redirected.unwrap();
        assert_eq!(origin, named);
        assert!(!origin.contains("s3cret"), "{origin}");
        assert_eq!(requests.len(), 2);
    }
    for status in [301, 302, 303, 308] {
        let elsewhere = with(answer(status, ""), "Location", "https://cdn.example/a");
        let (dated, _) = blob(&reached, Vec::new(), vec![elsewhere]);
        assert!(dated.unwrap().redirected.is_some());
    }
    let (dated, _) = blob(&reached, Vec::new(), vec![answer(302, "")]);
    assert_eq!(dated.unwrap().redirected.as_deref(), Some(unparsed));
}

#[test]
fn a_blob_no_registry_has_or_whose_content_is_another_s_is_not_read() {
    let reached = reached(&of("https://registry.example", "acme/app"));
    let (gone, _) = blob(&reached, Vec::new(), vec![answer(404, "")]);
    assert_eq!(
        gone.unwrap_err(),
        Failure::answered(
            "repository",
            404,
            "an image's config was answered with 404; check the names and ids the config gives"
        )
    );
    let (other, _) = blob(&reached, Vec::new(), vec![answer(200, "{}")]);
    assert_eq!(
        other.unwrap_err(),
        Failure::at(
            "repository",
            "an image's config could not be read: the content's digest is not the one it was asked for by"
        )
    );
}

#[test]
fn a_cdn_that_cannot_be_reached_fails_at_blobs() {
    let options = OciOptions {
        blobs: Some(vec!["https://cdn.example/".to_owned()]),
        ..of("https://registry.example", "acme/app")
    };
    let reached = reaching(&options, None);
    let (dated, _) = blob(
        &reached,
        Vec::new(),
        vec![redirect("https://cdn.example/a")],
    );
    let failure = dated.unwrap_err();
    assert_eq!(failure.key, "blobs");
    assert!(failure.unreachable);
    assert_eq!(
        reached.bases,
        ["https://registry.example", "https://cdn.example"]
    );
}

#[test]
fn a_failure_is_unreachable_or_unreadable_and_a_doctor_s_finding_at_its_key() {
    let unreachable = Failure::unreached("registry", "down");
    assert_eq!(
        Unpolled::unread(unreachable.clone()),
        Unpolled::Unreachable("down".to_owned())
    );
    assert_eq!(
        Unpolled::unread(Failure::at("auth", "refused")),
        Unpolled::Unreadable("refused".to_owned())
    );
    assert_eq!(
        Unpolled::unread(Failure::answered("token", 401, "refused")),
        Unpolled::Answered {
            status: 401,
            reason: "refused".to_owned()
        }
    );
    let read = Failure::read(
        "repository",
        &herald_wire::SourceError::Answered {
            what: "the tags",
            status: 404,
        },
    );
    assert_eq!((read.key, read.status), ("repository", Some(404)));
    assert_eq!(
        Failure::read(
            "repository",
            &herald_wire::SourceError::Unreadable {
                what: "the tags",
                reason: "no".to_owned(),
            }
        )
        .status,
        None
    );
    assert_eq!(
        super::super::probed(unreachable),
        Probed {
            key: "registry",
            why: "down".to_owned(),
            note: false
        }
    );
}
