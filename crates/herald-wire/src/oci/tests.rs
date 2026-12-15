use herald_testing::ScriptedHttp;
use jiff::Timestamp;
use lunarlight_http::{Headers, Response};

use super::*;

mod wire;

const GHCR_URL: &str = "https://ghcr.io";

const CHALLENGE: &str =
    r#"Bearer realm="https://ghcr.io/token",service="ghcr.io",scope="repository:acme/app:pull""#;

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body.as_bytes().to_vec())
}

fn challenged() -> Response {
    Response {
        most: usize::MAX,
        headers: Headers::received([("WWW-Authenticate", CHALLENGE)]),
        ..answer(401, "")
    }
}

fn tags(tags: &[&str]) -> Response {
    answer(
        200,
        &serde_json::json!({ "name": "acme/app", "tags": tags }).to_string(),
    )
}

fn created(at: &str) -> Response {
    answer(
        200,
        &format!(r#"{{"annotations":{{"org.opencontainers.image.created":"{at}"}}}}"#),
    )
}

fn now() -> Timestamp {
    "2026-11-17T12:00:00Z".parse().unwrap()
}

fn pulled(
    reached: &Reached,
    http: &ScriptedHttp,
    unseen: &(dyn Fn(&str) -> bool + Sync),
    most: usize,
) -> Result<Pulled, Failure> {
    let repository = Repository {
        reached,
        name: "acme/app",
    };
    pollster::block_on(repository.pulled(http, unseen, most, now()))
}

fn authorization(request: &lunarlight_http::Request) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("Authorization"))
        .map(|(_, value)| value.expose().to_string())
}

#[test]
fn a_public_pull_lists_every_tag_with_an_anonymous_token_and_dates_the_last_unseen_ones() {
    let reached = Reached::naming(GHCR_URL, None);
    let http = ScriptedHttp::new(vec![
        challenged(),
        answer(200, r#"{"token":"anon"}"#),
        tags(&["1.0", "1.1", "2.0"]),
        created("2026-01-01T00:00:00Z"),
    ]);
    let found = pulled(&reached, &http, &|tag| tag != "1.0", 1).unwrap();
    assert_eq!(
        found,
        Pulled {
            tags: vec!["1.0".to_owned(), "1.1".to_owned(), "2.0".to_owned()],
            dated: vec![("2.0".to_owned(), "2026-01-01T00:00:00Z".parse().unwrap())],
        }
    );
    let requests = http.requests();
    assert_eq!(
        requests[1].url.expose().as_str(),
        "https://ghcr.io/token?service=ghcr.io&scope=repository%3Aacme%2Fapp%3Apull"
    );
    assert_eq!(authorization(&requests[1]), None);
    assert_eq!(
        requests[3].url.expose().as_str(),
        "https://ghcr.io/v2/acme/app/manifests/2.0"
    );
    assert_eq!(requests.len(), 4);
}

#[test]
fn a_pull_with_credentials_takes_them_to_the_token_service_as_basic_and_its_token_on() {
    let reached = Reached::naming(
        GHCR_URL,
        Some((
            "herald".to_owned(),
            lunarlight_secret::Secret::named("GITHUB_TOKEN", "job-token"),
        )),
    );
    let http = ScriptedHttp::new(vec![
        challenged(),
        answer(200, r#"{"token":"issued"}"#),
        tags(&["1.0"]),
        created("2026-01-01T00:00:00Z"),
    ]);
    let found = pulled(&reached, &http, &|_| true, 1).unwrap();
    assert_eq!(found.tags, ["1.0"]);
    let requests = http.requests();
    assert_eq!(authorization(&requests[0]), None);
    assert_eq!(
        authorization(&requests[1]),
        Some(format!(
            "Basic {}",
            herald_core::basic("herald", "job-token")
        ))
    );
    assert_eq!(
        authorization(&requests[2]).as_deref(),
        Some("Bearer issued")
    );
    assert_eq!(
        authorization(&requests[3]).as_deref(),
        Some("Bearer issued")
    );
    assert_eq!(requests.len(), 4);
}

#[test]
fn a_repository_the_registry_has_none_of_lists_nothing_and_fails_a_pull() {
    let reached = Reached::naming("https://registry.example", None);
    let repository = Repository {
        reached: &reached,
        name: "acme/app",
    };
    let http = ScriptedHttp::new(vec![answer(404, r#"{"errors":[{"code":"NAME_UNKNOWN"}]}"#)]);
    let mut session = repository.session(&http);
    assert!(
        pollster::block_on(repository.listed(&mut session))
            .unwrap()
            .is_none()
    );
    let http = ScriptedHttp::new(vec![answer(404, "")]);
    let failure = pulled(&reached, &http, &|_| true, 30).unwrap_err();
    assert_eq!(failure.key, "repository");
    assert_eq!(failure.why, "the registry has no repository acme/app");
    assert_eq!(failure.status, Some(404));
    let paged = Response {
        most: usize::MAX,
        headers: Headers::received(vec![(
            "Link".to_owned(),
            r#"</v2/acme/app/tags/list?n=1000&last=1.0>; rel="next""#.to_owned(),
        )]),
        ..tags(&["1.0"])
    };
    let http = ScriptedHttp::new(vec![paged, answer(404, "")]);
    let mut session = repository.session(&http);
    let failure = pollster::block_on(repository.listed(&mut session)).unwrap_err();
    assert_eq!(failure.key, "repository");
    assert_eq!(http.requests().len(), 2);
}

#[test]
fn a_public_pull_names_no_tag_moving() {
    let reached = Reached::naming(GHCR_URL, None);
    let http = ScriptedHttp::new(vec![tags(&["latest", "1.0"])]);
    let found = pulled(&reached, &http, &|_| false, 30).unwrap();
    assert_eq!(found.tags, ["latest", "1.0"]);
    assert_eq!(found.dated, Vec::new());
}

#[test]
fn a_token_service_refusing_an_anonymous_token_is_a_refused_pull() {
    let reached = Reached::naming(GHCR_URL, None);
    let http = ScriptedHttp::new(vec![
        challenged(),
        answer(
            403,
            r#"{"errors":[{"code":"DENIED","message":"requested access to the resource is denied"}]}"#,
        ),
    ]);
    let failure = pulled(&reached, &http, &|_| true, 30).unwrap_err();
    assert!(failure.refused());
    assert!(!failure.unreachable);
}

#[test]
fn a_registry_out_of_reach_is_an_unreachable_pull_and_not_a_refused_one() {
    let reached = Reached::naming(GHCR_URL, None);
    let failure = pulled(&reached, &ScriptedHttp::new(Vec::new()), &|_| true, 30).unwrap_err();
    assert!(failure.unreachable);
    assert!(!failure.refused());
}

#[test]
fn a_public_registry_asks_its_own_origin_and_ghcr_s_blob_host() {
    let ghcr = Reached::naming(GHCR_URL, None);
    assert_eq!(
        ghcr.asked(),
        [
            "https://ghcr.io",
            "https://pkg-containers.githubusercontent.com"
        ]
    );
    assert_eq!(ghcr.name, GHCR);
    assert!(ghcr.credentials.is_none());
    assert_eq!(
        Reached::naming("https://Containers.GHE.example/", None).asked(),
        ["https://Containers.GHE.example"]
    );
}

fn blob(reached: &Reached, http: &ScriptedHttp) -> Result<Blob, Failure> {
    let mut session = Session::new(reached, http, "repository:acme/app:pull".to_owned());
    let request = session.get("/v2/acme/app/blobs/sha256:a");
    pollster::block_on(session.blob(request))
}

fn redirect(location: &str) -> Response {
    Response {
        most: usize::MAX,
        headers: Headers::received(vec![("Location".to_owned(), location.to_owned())]),
        ..answer(307, "")
    }
}

#[test]
fn a_blob_redirected_on_the_registry_is_asked_with_its_token_and_on_its_blob_host_without_it() {
    let reached = Reached::naming(GHCR_URL, None);
    let hosted = format!("{}/ghcr1/blobs/a?sig=s3cret", GHCR_BLOBS[0]);
    for (location, asked, token) in [
        (
            "/storage/a",
            "https://ghcr.io/storage/a",
            Some("Bearer anon"),
        ),
        (hosted.as_str(), hosted.as_str(), None),
    ] {
        let http = ScriptedHttp::new(vec![
            challenged(),
            answer(200, r#"{"token":"anon"}"#),
            redirect(location),
            answer(200, "{}"),
        ]);
        let Blob::Read(read) = blob(&reached, &http).unwrap() else {
            panic!("{location} is followed");
        };
        assert_eq!(read.status, 200);
        let requests = http.requests();
        assert_eq!(requests.len(), 4);
        assert_eq!(requests[3].url.expose().as_str(), asked);
        assert_eq!(authorization(&requests[3]).as_deref(), token);
    }
}

#[test]
fn a_blob_redirected_anywhere_else_or_to_an_address_naming_a_user_is_not_followed() {
    let reached = Reached::naming(GHCR_URL, None);
    let unparsed = "an address that is not a web URL";
    let user = GHCR_BLOBS[0].replacen("https://", "https://me:s3cret@", 1);
    for (location, named) in [
        (
            "https://cdn.example/a?Signature=s3cret",
            "https://cdn.example",
        ),
        (user.as_str(), unparsed),
        ("relative/a?Signature=s3cret", unparsed),
    ] {
        let http = ScriptedHttp::new(vec![redirect(location)]);
        let Blob::Redirected(origin) = blob(&reached, &http).unwrap() else {
            panic!("{location} is not followed");
        };
        assert_eq!(origin, named);
        assert_eq!(http.requests().len(), 1);
    }
}

fn challenged_from(origin: &str) -> Response {
    Response {
        most: usize::MAX,
        headers: Headers::received(vec![(
            "WWW-Authenticate".to_owned(),
            format!(r#"Bearer realm="{origin}/token",service="registry""#),
        )]),
        ..answer(401, "")
    }
}

#[test]
fn a_token_is_asked_of_the_auth_the_registry_trusts_and_of_no_other_origin() {
    let mut reached = Reached::naming("https://registry.example", None);
    let http = ScriptedHttp::new(vec![challenged_from("https://auth.example")]);
    let failure = pulled(&reached, &http, &|_| false, 30).unwrap_err();
    assert_eq!(failure.key, "auth");
    assert!(
        failure.why.contains("https://auth.example"),
        "{}",
        failure.why
    );
    assert_eq!(http.requests().len(), 1);

    reached.auth = Some("https://auth.example".to_owned());
    let http = ScriptedHttp::new(vec![
        challenged_from("https://auth.example"),
        answer(200, r#"{"token":"anon"}"#),
        tags(&["1.0"]),
    ]);
    assert_eq!(
        pulled(&reached, &http, &|_| false, 30).unwrap().tags,
        ["1.0"]
    );
    let requests = http.requests();
    assert_eq!(
        requests[1].url.expose().as_str(),
        "https://auth.example/token?service=registry&scope=repository%3Aacme%2Fapp%3Apull"
    );
    assert_eq!(authorization(&requests[2]).as_deref(), Some("Bearer anon"));
}

#[test]
fn a_listing_may_hold_as_many_tags_as_most_tags_and_not_one_more() {
    let mut reached = Reached::naming(GHCR_URL, None);
    reached.most_tags = 2;
    let http = ScriptedHttp::new(vec![tags(&["1.0", "2.0"])]);
    assert_eq!(
        pulled(&reached, &http, &|_| false, 30).unwrap().tags,
        ["1.0", "2.0"]
    );
    let http = ScriptedHttp::new(vec![tags(&["1.0", "2.0", "3.0"])]);
    let failure = pulled(&reached, &http, &|_| false, 30).unwrap_err();
    assert_eq!(failure.key, "most_tags");
    assert_eq!(
        failure.why,
        "acme/app lists more than 2 tags, most_tags; raise it, or name another repository"
    );
}

#[test]
fn a_tag_whose_image_names_no_time_is_dated_when_the_registry_answered_for_it() {
    let reached = Reached::naming(GHCR_URL, None);
    let manifest = Response {
        most: usize::MAX,
        headers: Headers::received(vec![(
            "Date".to_owned(),
            "Tue, 17 Nov 2026 11:00:00 GMT".to_owned(),
        )]),
        ..answer(200, r#"{"config":{"digest":"sha256:a"}}"#)
    };
    let http = ScriptedHttp::new(vec![
        tags(&["1.0"]),
        manifest,
        redirect("https://cdn.example/a"),
    ]);
    let found = pulled(&reached, &http, &|_| true, 1).unwrap();
    assert_eq!(
        found.dated,
        [("1.0".to_owned(), "2026-11-17T11:00:00Z".parse().unwrap())]
    );
    assert_eq!(http.requests().len(), 3);
}

#[test]
fn a_tag_s_time_is_believed_only_within_five_minutes_past_the_round() {
    let late: Timestamp = "2026-11-17T12:06:00Z".parse().unwrap();
    let seen: Timestamp = "2026-11-17T11:00:00Z".parse().unwrap();
    let dated = Dated {
        created: Some(late),
        seen: Some(seen),
        redirected: None,
    };
    assert_eq!(dated.occurred(None, now()), seen);
    assert_eq!(Dated::default().occurred(None, now()), now());
    assert_eq!(Dated::default().occurred(Some(seen), now()), seen);
}

#[test]
fn a_failure_tells_whether_the_registry_was_reached_and_the_status_it_answered() {
    use herald_core::ReadFailure;

    let unreached = Failure::unreached("registry", "reset");
    assert_eq!(
        (
            unreached.reached(),
            unreached.status(),
            unreached.to_string()
        ),
        (false, None, "reset".to_owned())
    );
    let answered = Failure::answered("repository", 404, "none");
    assert_eq!((answered.reached(), answered.status()), (true, Some(404)));
    assert!(!answered.rate_limited());
}
