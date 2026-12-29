use herald_core::{Facts, Sent, Waits};
use herald_ports::Unread;
use herald_testing::ScriptedHttp;
use jiff::{SignedDuration, Timestamp};
use lunarlight_crypto::{decode_base64url, encode_base64url};
use lunarlight_http::{Headers, Method, Request, Response};
use lunarlight_secret::Secret;
use serde_json::Value;

use super::google::{self, Assertion};
use super::microsoft::{self, App, Cloud};
use super::{Held, MARGIN, Service, TOKEN_ANSWER, asking, form};

const SERVICE: Service = Service {
    name: "The sign-in",
    token: "SIGN_IN_TOKEN",
    longest: SignedDuration::from_secs(3600),
};

fn minted() -> String {
    ["min", "ted"].concat()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(
        status,
        Headers::received([("Content-Type", "application/json")]),
        body.as_bytes(),
    )
}

fn granted(expires_in: &str) -> Response {
    answer(
        200,
        &format!(
            r#"{{"access_token":"{}","expires_in":{expires_in}}}"#,
            minted()
        ),
    )
}

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap_or(Timestamp::UNIX_EPOCH)
}

fn body(request: &Request) -> String {
    String::from_utf8_lossy(&request.body).into_owned()
}

fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(named, _)| named.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.expose().to_string())
}

#[test]
fn a_held_token_is_sent_until_its_end_and_never_after() {
    let held = Held::default();
    assert_eq!(held.current(at(0)), None);
    let token = Secret::named("t", minted());
    held.keep(&token, at(100));
    assert_eq!(held.current(at(99)), Some(token));
    assert_eq!(held.current(at(100)), None);
    assert_eq!(held.current(at(101)), None);
}

#[test]
fn a_granted_token_is_named_as_its_service_names_it_and_lasts_at_most_its_longest() {
    let (token, lasts) = SERVICE.signed(granted("120"), Waits::DEFAULT).unwrap();
    assert_eq!(
        (token.name(), token.expose().as_str(), lasts),
        (
            Some("SIGN_IN_TOKEN"),
            minted().as_str(),
            SignedDuration::from_secs(120)
        )
    );
    let (_, lasts) = SERVICE.signed(granted("99999"), Waits::DEFAULT).unwrap();
    assert_eq!(lasts, SERVICE.longest);
    let (_, lasts) = SERVICE.signed(granted("-5"), Waits::DEFAULT).unwrap();
    assert_eq!(lasts, SignedDuration::ZERO);
    let (_, lasts) = SERVICE
        .signed(granted("18446744073709551615"), Waits::DEFAULT)
        .unwrap();
    assert_eq!(lasts, SERVICE.longest);
    let (_, lasts) = SERVICE.signed(granted("\"120\""), Waits::DEFAULT).unwrap();
    assert_eq!(lasts, SignedDuration::from_secs(120));
    let unnamed = answer(200, &format!(r#"{{"access_token":"{}"}}"#, minted()));
    assert_eq!(
        SERVICE.signed(unnamed, Waits::DEFAULT).unwrap().1,
        SignedDuration::ZERO
    );
}

#[test]
fn an_answer_without_a_token_herald_can_send_gives_none() {
    for body in [
        r#"{"expires_in":60}"#,
        r#"{"access_token":"","expires_in":60}"#,
        r#"{"access_token":"a b","expires_in":60}"#,
        r#"{"access_token":"a\r\nb","expires_in":60}"#,
        r#"{"access_token":"\u00e9","expires_in":60}"#,
        r#"{"access_token":"a","expires_in":1.5}"#,
        r#"{"access_token":"a","scope":["b"]}"#,
        r#"{"error":"invalid_grant"}"#,
        "not json",
    ] {
        assert_eq!(
            SERVICE.signed(answer(200, body), Waits::DEFAULT),
            Err(Sent::Refused(
                "The sign-in answered with no token herald can send".into()
            )),
            "{body}"
        );
    }
}

#[test]
fn a_refusal_is_named_by_its_error_and_first_code_alone() {
    let cases = [
        (
            r#"{"error":"invalid_client","error_description":"secret words","error_codes":[7000215,1]}"#,
            "invalid_client (AADSTS7000215)",
        ),
        (r#"{"error":"invalid_grant"}"#, "invalid_grant"),
        (r#"{"error_codes":[50034]}"#, "AADSTS50034"),
        (r#"{"error":"Not_Lowercase"}"#, ""),
        (&format!(r#"{{"error":"{}"}}"#, "a".repeat(65)), ""),
        ("{}", ""),
    ];
    for (body, named) in cases {
        let Err(Sent::Refused(why)) = SERVICE.signed(answer(400, body), Waits::DEFAULT) else {
            panic!("{body} was not refused");
        };
        assert!(why.contains("The sign-in"), "{why}");
        assert!(why.contains(named), "{why} names {named}");
        assert!(!why.contains("secret words"), "{why}");
    }
    let edge = format!(r#"{{"error":"{}"}}"#, "a".repeat(64));
    let Err(Sent::Refused(why)) = SERVICE.signed(answer(400, &edge), Waits::DEFAULT) else {
        panic!("not refused");
    };
    assert!(why.contains(&"a".repeat(64)), "{why}");
}

#[test]
fn a_sign_in_asked_to_wait_waits() {
    let limited = Response::new(429, Headers::received([("Retry-After", "7")]), Vec::new());
    assert_eq!(
        SERVICE.signed(limited, Waits::DEFAULT),
        Err(Sent::RetryAfter(SignedDuration::from_secs(7)))
    );
}

#[test]
fn a_probe_says_whether_a_token_was_given_and_why_not() {
    assert_eq!(SERVICE.probed(granted("60")), Ok(()));
    assert_eq!(
        SERVICE.probed(answer(200, "{}")),
        Err("The sign-in answered with no token herald can send".into())
    );
    let refused = SERVICE
        .probed(answer(401, r#"{"error":"invalid_client"}"#))
        .unwrap_err();
    assert!(refused.contains("invalid_client"), "{refused}");
    let limited = Response::new(
        429,
        Headers::received([("Retry-After", "7")]),
        br#"{"error":"slow_down"}"#.to_vec(),
    );
    assert_eq!(
        SERVICE.probed(limited),
        Err("The sign-in refused it with 429, and asked to wait 7s; herald sent more than the platform takes at once".to_owned())
    );
}

#[test]
fn a_sign_in_that_gave_no_token_is_said_as_its_answer_says() {
    assert_eq!(
        SERVICE.unsigned(Sent::RetryAfter(SignedDuration::from_secs(3))),
        "The sign-in asked herald to wait 3s to sign in"
    );
    assert_eq!(SERVICE.unsigned(Sent::Refused("no".into())), "no");
    assert_eq!(
        SERVICE.unsigned(Sent::Landed(Facts::default())),
        "The sign-in answered with no token herald can send"
    );
}

fn tokened(
    held: &Held,
    http: &ScriptedHttp,
    now: Timestamp,
    asked: Result<Request, String>,
) -> Result<Result<Secret<String>, Sent>, Unread> {
    pollster::block_on(SERVICE.token(held, (http, now, Waits::DEFAULT), || async { asked }))
}

#[test]
fn a_token_is_asked_for_once_and_held_until_its_margin_before_its_end() {
    let held = Held::default();
    let http = ScriptedHttp::new(vec![granted("3600"), granted("3600")]);
    let request = asking("https://login.example/token".into(), "a=b".into());
    let first = tokened(&held, &http, at(0), Ok(request.clone())).unwrap();
    assert_eq!(first.map(|token| token.expose().to_owned()), Ok(minted()));
    assert_eq!(http.requests(), vec![request.clone()]);
    let until = 3600 - MARGIN.as_secs();
    assert!(tokened(&held, &http, at(until - 1), Err("unasked".into())).is_ok_and(|t| t.is_ok()));
    assert_eq!(http.requests().len(), 1);
    assert!(tokened(&held, &http, at(until), Ok(request)).is_ok_and(|t| t.is_ok()));
    assert_eq!(http.requests().len(), 2);
}

#[test]
fn a_token_that_lasts_less_than_the_margin_is_sent_once_and_not_held() {
    let held = Held::default();
    let http = ScriptedHttp::new(vec![granted("10")]);
    let request = asking("https://login.example/token".into(), String::new());
    assert!(tokened(&held, &http, at(0), Ok(request)).is_ok_and(|t| t.is_ok()));
    assert_eq!(held.current(at(0)), None);
}

#[test]
fn a_sign_in_that_cannot_be_asked_or_is_refused_gives_no_token() {
    let held = Held::default();
    let http = ScriptedHttp::new(vec![answer(400, r#"{"error":"invalid_grant"}"#)]);
    assert_eq!(
        tokened(&held, &http, at(0), Err("unnamed".into())).unwrap(),
        Err(Sent::Refused("unnamed".into()))
    );
    assert_eq!(http.requests().len(), 0);
    let request = asking("https://login.example/token".into(), String::new());
    let refused = tokened(&held, &http, at(0), Ok(request)).unwrap();
    assert!(matches!(refused, Err(Sent::Refused(why)) if why.contains("invalid_grant")));
    assert_eq!(held.current(at(0)), None);
    let silent = ScriptedHttp::new(Vec::new());
    let request = asking("https://login.example/token".into(), String::new());
    assert!(tokened(&held, &silent, at(0), Ok(request)).is_err());
}

#[test]
fn a_sign_in_is_a_sealed_form_accepting_json_alone() {
    assert_eq!(form(&[("a", "b c"), ("d", "e&f=")]), "a=b%20c&d=e%26f%3D");
    let request = asking("https://login.example/token".into(), "a=b".into());
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url.expose().as_str(), "https://login.example/token");
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        header(&request, "Accept").as_deref(),
        Some("application/json")
    );
    assert!(header(&request, "User-Agent").is_some());
    assert_eq!(request.most, Some(TOKEN_ANSWER));
    assert!(request.sealed);
    assert_eq!(body(&request), "a=b");
}

#[test]
fn each_microsoft_cloud_names_the_hosts_microsoft_documents_for_it() {
    assert_eq!(Cloud::default(), Cloud::Public);
    let hosts: Vec<(&str, &str)> = [Cloud::Public, Cloud::GccHigh, Cloud::Dod, Cloud::China]
        .into_iter()
        .map(|cloud| (cloud.login(), cloud.graph()))
        .collect();
    assert_eq!(
        hosts,
        [
            (
                "https://login.microsoftonline.com",
                "https://graph.microsoft.com"
            ),
            (
                "https://login.microsoftonline.us",
                "https://graph.microsoft.us"
            ),
            (
                "https://login.microsoftonline.us",
                "https://dod-graph.microsoft.us"
            ),
            (
                "https://login.chinacloudapi.cn",
                "https://microsoftgraph.chinacloudapi.cn"
            ),
        ]
    );
    assert_eq!(microsoft::LIFETIME, SignedDuration::from_secs(3600));
    assert_eq!(microsoft::SIGN_IN, "Microsoft's sign-in service");
}

#[test]
fn a_microsoft_app_signs_in_with_its_secret_for_its_resource_s_default_scope() {
    let secret = Secret::named("SECRET", ["pass", "word"].concat());
    let app = App {
        login: "https://login.microsoftonline.com/",
        tenant: "contoso.onmicrosoft.com",
        client_id: "app",
        secret: &secret,
        resource: "https://graph.microsoft.com/",
    };
    let request = app.signing_in("app's tenant").unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://login.microsoftonline.com/contoso.onmicrosoft.com/oauth2/v2.0/token"
    );
    assert_eq!(
        body(&request),
        format!(
            "grant_type=client_credentials&client_id=app&client_secret={}&scope=https%3A%2F%2Fgraph.microsoft.com%2F.default",
            secret.expose()
        )
    );
    assert!(request.sealed);
    let stray = App {
        tenant: "..",
        ..app
    };
    assert_eq!(
        stray.signing_in("app's tenant").unwrap_err().to_string(),
        herald_core::Declined::Unnamed("app's tenant").to_string()
    );
}

#[test]
fn an_assertion_lunarlight_cannot_write_says_why() {
    let unissued = Assertion {
        issuer: "",
        subject: "releases@example.org",
        scope: "https://www.googleapis.com/auth/gmail.send",
        issued: at(1_000),
    };
    assert!(unissued.signing_input().is_err());
}

#[test]
fn a_google_refresh_token_is_exchanged_as_its_client_with_its_secret_where_it_has_one() {
    let refresh = Secret::named("REFRESH", ["re", "fresh"].concat());
    let secret = Secret::named("CLIENT", ["sec", "ret"].concat());
    let request = google::refreshing("client.apps", Some(&secret), &refresh).unwrap();
    assert_eq!(request.url.expose().as_str(), google::TOKEN_URL);
    assert_eq!(
        body(&request),
        "grant_type=refresh_token&client_id=client.apps&refresh_token=refresh&client_secret=secret"
    );
    assert!(request.sealed);
    let public = google::refreshing("client.apps", None, &refresh).unwrap();
    assert_eq!(
        body(&public),
        "grant_type=refresh_token&client_id=client.apps&refresh_token=refresh"
    );
    assert_eq!(google::TOKEN_URL, "https://oauth2.googleapis.com/token");
    assert_eq!(google::SIGN_IN, "Google's sign-in service");
    assert_eq!(google::LIFETIME, SignedDuration::from_secs(3600));
}

#[test]
fn a_google_service_account_asserts_its_claims_for_an_hour_and_exchanges_them_signed() {
    let assertion = Assertion {
        issuer: "herald@project.iam.gserviceaccount.com",
        subject: "releases@example.org",
        scope: "https://www.googleapis.com/auth/gmail.send",
        issued: at(1_000),
    };
    let input = assertion.signing_input().unwrap();
    let (header, claims) = input.split_once('.').unwrap();
    let decoded =
        |part: &str| -> Value { serde_json::from_slice(&decode_base64url(part).unwrap()).unwrap() };
    assert_eq!(
        decoded(header),
        serde_json::json!({"alg": "RS256", "typ": "JWT"})
    );
    assert_eq!(
        decoded(claims),
        serde_json::json!({
            "iss": "herald@project.iam.gserviceaccount.com",
            "scope": "https://www.googleapis.com/auth/gmail.send",
            "aud": "https://oauth2.googleapis.com/token",
            "exp": 4_600,
            "iat": 1_000,
            "sub": "releases@example.org",
        })
    );
    assert_eq!(
        input,
        format!(
            "{}.{}",
            encode_base64url(br#"{"alg":"RS256","typ":"JWT"}"#),
            encode_base64url(concat!(
                r#"{"aud":"https://oauth2.googleapis.com/token","exp":4600,"iat":1000,"#,
                r#""iss":"herald@project.iam.gserviceaccount.com","#,
                r#""scope":"https://www.googleapis.com/auth/gmail.send","sub":"releases@example.org"}"#
            )
            .as_bytes())
        )
    );
    let request = google::asserting(&input, b"signed").unwrap();
    assert_eq!(request.url.expose().as_str(), google::TOKEN_URL);
    assert_eq!(
        body(&request),
        format!(
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={input}.{}",
            encode_base64url(b"signed")
        )
    );
    assert!(request.sealed);
}

#[test]
fn a_refusal_is_named_exactly_by_a_short_lowercase_error_and_its_first_code() {
    let long = format!(r#"{{"error":"{}"}}"#, "a".repeat(65));
    let edge = format!(r#"{{"error":"{}"}}"#, "a".repeat(64));
    for (body, said) in [
        (
            r#"{"error":"invalid_client","error_description":"AADSTS7000215: secret p1","error_codes":[7000215,9]}"#,
            "invalid_client (AADSTS7000215)".to_owned(),
        ),
        (r#"{"error":"invalid_client"}"#, "invalid_client".to_owned()),
        (r#"{"error_codes":[700016]}"#, "AADSTS700016".to_owned()),
        (r#"{"error":"Not A Code p1"}"#, String::new()),
        (r#"{"error":"Ab"}"#, String::new()),
        (long.as_str(), String::new()),
        (edge.as_str(), "a".repeat(64)),
        ("not json p1", String::new()),
    ] {
        let refused = match said.as_str() {
            "" => "The sign-in refused it with 401".to_owned(),
            said => format!("The sign-in refused it with 401: {said}"),
        };
        let refused =
            format!("{refused}; check the credential herald sends, and that it has not expired");
        let answered = || answer(401, body);
        assert_eq!(SERVICE.probed(answered()), Err(refused.clone()), "{body}");
        assert_eq!(
            SERVICE.signed(answered(), Waits::DEFAULT),
            Err(Sent::Refused(refused)),
            "{body}"
        );
    }
}

#[test]
fn a_google_sign_in_holding_its_credentials_empty_as_a_preview_does_is_written_with_them_empty() {
    let refresh = Secret::named("REFRESH", "");
    let secret = Secret::named("CLIENT", "");
    let previewed = google::refreshing("client.apps", Some(&secret), &refresh).unwrap();
    assert_eq!(
        body(&previewed),
        "grant_type=refresh_token&client_id=client.apps&refresh_token=&client_secret="
    );
    assert!(previewed.sealed);
    assert_eq!(previewed.most, Some(TOKEN_ANSWER));
    let sent = google::refreshing(
        "client.apps",
        Some(&Secret::named("CLIENT", "c")),
        &Secret::named("REFRESH", "r"),
    )
    .unwrap();
    assert_eq!(previewed.headers, sent.headers);
    assert_eq!(previewed.url.expose(), sent.url.expose());
    assert!(google::refreshing("", None, &refresh).is_err());
}
