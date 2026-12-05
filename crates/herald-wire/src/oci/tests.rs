use herald_ports::Response;
use herald_testing::ScriptedHttp;
use jiff::Timestamp;

use super::*;

mod wire;

const GHCR_URL: &str = "https://ghcr.io";

const CHALLENGE: &str =
    r#"Bearer realm="https://ghcr.io/token",service="ghcr.io",scope="repository:acme/app:pull""#;

fn answer(status: u16, body: &str) -> Response {
    Response {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    }
}

fn challenged() -> Response {
    Response {
        headers: vec![("WWW-Authenticate".to_owned(), CHALLENGE.to_owned())],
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

fn authorization(request: &herald_ports::Request) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("Authorization"))
        .map(|(_, value)| value.expose())
}

#[test]
fn a_public_pull_lists_every_tag_with_an_anonymous_token_and_dates_the_last_unseen_ones() {
    let reached = Reached::public(GHCR_URL);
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
        requests[1].url.expose(),
        "https://ghcr.io/token?service=ghcr.io&scope=repository%3Aacme%2Fapp%3Apull"
    );
    assert_eq!(authorization(&requests[1]), None);
    assert_eq!(
        requests[3].url.expose(),
        "https://ghcr.io/v2/acme/app/manifests/2.0"
    );
    assert_eq!(requests.len(), 4);
}

#[test]
fn a_public_pull_names_no_tag_moving() {
    let reached = Reached::public(GHCR_URL);
    let http = ScriptedHttp::new(vec![tags(&["latest", "1.0"])]);
    let found = pulled(&reached, &http, &|_| false, 30).unwrap();
    assert_eq!(found.tags, ["latest", "1.0"]);
    assert!(found.dated.is_empty());
}

#[test]
fn a_token_service_refusing_an_anonymous_token_is_a_refused_pull() {
    let reached = Reached::public(GHCR_URL);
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
    let reached = Reached::public(GHCR_URL);
    let failure = pulled(&reached, &ScriptedHttp::new(Vec::new()), &|_| true, 30).unwrap_err();
    assert!(failure.unreachable);
    assert!(!failure.refused());
}

#[test]
fn a_public_registry_asks_its_own_origin_and_ghcr_s_blob_host() {
    let ghcr = Reached::public(GHCR_URL);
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
        Reached::public("https://Containers.GHE.example/").asked(),
        ["https://Containers.GHE.example"]
    );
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
