use herald_crypto::{RingSigner, SystemRandom};
use herald_ports::signature;
use lunarlight_crypto::Algorithm;
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::world::*;
use crate::STOPPED;

const LAMBDA: [&str; 1] = ["lambda"];

fn hooked() -> String {
    CONFIG.replace(
        "repository = \"cli/cli\"",
        "repository = \"cli/cli\"\nwebhook = { secret = \"HERALD_WEBHOOK\" }",
    )
}

fn function(config: &str, handing: bool) -> Setup {
    let mut setup = setup(config);
    let mut vars = vec![
        ("AWS_LAMBDA_RUNTIME_API", "127.0.0.1:9001"),
        ("HERALD_WEBHOOK", "hook-secret"),
    ];
    if handing {
        vars.extend([
            ("AWS_LAMBDA_FUNCTION_NAME", "herald"),
            ("AWS_REGION", "eu-west-1"),
            ("AWS_ACCESS_KEY_ID", "AKID"),
            ("AWS_SECRET_ACCESS_KEY", "secret-key"),
            ("AWS_SESSION_TOKEN", "session"),
        ]);
    }
    for (name, value) in vars {
        setup.vars.insert(name.to_owned(), value.to_owned());
    }
    setup
}

fn webhook() -> Value {
    let signature = on_tokio(signature(
        &RingSigner::new(SystemRandom),
        Algorithm::HmacSha256,
        &Secret::named("HERALD_WEBHOOK", "hook-secret"),
        EVENT.as_bytes(),
    ))
    .unwrap();
    json!({
        "version": "2.0",
        "requestContext": { "http": { "method": "POST" } },
        "rawPath": "/hooks/cli",
        "rawQueryString": "",
        "headers": {
            "x-hub-signature-256": format!("sha256={}", lunarlight_crypto::encode_hex(&signature)),
            "x-github-event": "release",
            "x-github-delivery": "d-1",
        },
        "body": EVENT,
        "isBase64Encoded": false,
    })
}

fn replied(response: http::Response<Vec<u8>>) -> Value {
    serde_json::from_str(&crate::lambda::replied(response).unwrap().expose()).unwrap()
}

fn invoked(world: &World, events: Vec<Value>) {
    world.state.lock().unwrap().invocations.extend(events);
}

fn given(world: &World) -> Vec<(String, Value)> {
    world.state.lock().unwrap().given.clone()
}

#[test]
fn a_webhook_is_answered_its_work_handed_to_the_function_and_announced_there_once() {
    let world = World::default();
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        )],
    );
    invoked(&world, vec![webhook(), json!({ "source": "aws.events" })]);
    let run = herald(&function(&hooked(), true), &world, &LAMBDA);
    assert_eq!(run.code, STOPPED, "{}{}", run.out, run.err);
    let given = given(&world);
    let paths: Vec<&str> = given.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "request-1/response",
            "request-2/response",
            "request-3/response"
        ],
        "{}",
        run.out
    );
    assert_eq!(given[0].1["statusCode"], json!(202), "{}", run.out);
    assert_eq!(given[0].1["isBase64Encoded"], json!(false));
    assert!(!run.out.contains("could not be handed on"), "{}", run.out);
    assert!(
        run.out.contains("releases: announced (post)"),
        "{}",
        run.out
    );
    assert!(
        run.out
            .ends_with("the runtime API could not be reached: https://elsewhere.example could not be reached: no answer is scripted; the function stops\n"),
        "{}",
        run.out
    );
    let seen = world.state.lock().unwrap().seen.clone();
    assert_eq!(
        seen.iter()
            .filter(|line| line.ends_with("/channels/1566200000000000100/messages"))
            .count(),
        1
    );
}

#[test]
fn work_that_cannot_be_handed_on_is_done_before_the_answer() {
    for handing in [false, true] {
        let world = World::default();
        world.state.lock().unwrap().handing = Some(500);
        discord(
            &world,
            &[(
                "/channels/1566200000000000100/messages",
                200,
                r#"{"id":"1"}"#,
            )],
        );
        invoked(&world, vec![webhook()]);
        let run = herald(&function(&hooked(), handing), &world, &LAMBDA);
        assert!(
            run.out.contains("releases: announced (post)"),
            "{}",
            run.out
        );
        assert_eq!(
            run.out.contains(
                "the work could not be handed on, as Lambda answered 500; it is done now"
            ),
            handing,
            "{}",
            run.out
        );
        assert_eq!(given(&world).len(), 1);
    }
}

#[test]
fn work_whose_event_is_larger_than_lambda_takes_is_done_now_without_handing_it_on() {
    let run = |most: &str| {
        let world = World::default();
        discord(
            &world,
            &[(
                "/channels/1566200000000000100/messages",
                200,
                r#"{"id":"1"}"#,
            )],
        );
        invoked(&world, vec![webhook()]);
        let mut setup = function(&hooked(), true);
        setup
            .vars
            .insert(crate::lambda::EVENT_MOST.to_owned(), most.to_owned());
        let run = herald(&setup, &world, &LAMBDA);
        let handed = given(&world).len() == 2;
        (run.out, handed)
    };
    let (out, handed) = run("10");
    assert!(!handed, "{out}");
    let size: usize = out
        .split("its event of ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|size| size.parse().ok())
        .unwrap_or_else(|| panic!("{out}"));
    let refused = format!(
        "is larger than the 10 bytes {} lets an event carry; it is done now",
        crate::lambda::EVENT_MOST
    );
    assert!(out.contains(&refused), "{out}");
    assert!(!run(&(size - 1).to_string()).1);
    for handed_on in [size.to_string(), "0".to_owned(), "many".to_owned()] {
        let (out, handed) = run(&handed_on);
        assert!(handed, "{handed_on}: {out}");
    }
}

#[test]
fn an_event_herald_does_not_take_is_answered_as_an_error() {
    let world = World::default();
    invoked(&world, vec![json!({ "detail": "anything" })]);
    let run = herald(&function(CONFIG, false), &world, &LAMBDA);
    let given = given(&world);
    assert_eq!(given[0].0, "request-1/error");
    assert_eq!(
        given[0].1["errorMessage"],
        json!("herald takes requests, its own work and scheduled events alone")
    );
    assert!(run.out.contains("herald takes requests"), "{}", run.out);
}

#[test]
fn a_function_serves_the_endpoint_commands_are_posted_to_and_keeps_only_its_stores() {
    let posted = CONFIG.replace(
        "[sources.cli]",
        "[destinations.discord.interactions]\napplication = \"123456789012345678\"\nkey = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n[sources.cli]",
    );
    let run = herald(&function(&posted, false), &World::default(), &LAMBDA);
    assert_eq!(run.code, STOPPED, "{}{}", run.out, run.err);
    assert!(
        !run.out.contains("posted to herald's endpoint"),
        "{}",
        run.out
    );
    let cached = CONFIG.replace("kind = \"git-branch\"", "kind = \"actions-cache\"");
    let run = herald(&function(&cached, false), &World::default(), &LAMBDA);
    assert_eq!(run.code, STOPPED);
    assert!(
        run.err.contains("this herald keeps records in"),
        "{}",
        run.err
    );
}

#[test]
fn a_function_without_its_runtime_api_does_not_start() {
    let world = World::default();
    let run = herald(&setup(CONFIG), &world, &LAMBDA);
    assert_eq!(run.code, STOPPED);
    assert_eq!(
        run.err,
        "AWS_LAMBDA_RUNTIME_API is not set, so this is not running as a Lambda function's runtime\n"
    );
}

#[test]
fn a_function_whose_base_is_longer_than_a_route_may_be_does_not_start() {
    let config = based(&"a".repeat(3000));
    let run = herald(&function(&config, false), &World::default(), &LAMBDA);
    assert_eq!(run.code, STOPPED);
    assert!(run.err.contains("is not a path template"), "{}", run.err);
}

#[test]
fn a_runtime_api_that_refuses_stops_the_function_and_a_lost_answer_is_said() {
    let world = World::default();
    world.state.lock().unwrap().runtime = Some(500);
    let run = herald(&function(CONFIG, false), &world, &LAMBDA);
    assert!(
        run.out
            .ends_with("the runtime API answered 500; the function stops\n"),
        "{}",
        run.out
    );
    let world = World::default();
    world.state.lock().unwrap().unheard = true;
    invoked(&world, vec![json!({ "source": "aws.scheduler" })]);
    let run = herald(&function(CONFIG, false), &world, &LAMBDA);
    assert!(
        run.out.contains(
            "the answer to request-1 could not be given: https://elsewhere.example did not answer in time: no answer is scripted"
        ),
        "{}",
        run.out
    );
}

#[test]
fn a_wait_for_an_invocation_that_timed_out_is_asked_again() {
    let world = World::default();
    world.state.lock().unwrap().late = 2;
    invoked(&world, vec![json!({ "source": "aws.scheduler" })]);
    let run = herald(&function(CONFIG, false), &world, &LAMBDA);
    assert_eq!(run.code, STOPPED);
    assert_eq!(given(&world)[0].0, "request-1/response", "{}", run.out);
}

#[test]
fn an_invocation_that_cannot_be_read_is_failed_unanswered() {
    let world = World::default();
    world.state.lock().unwrap().deadline = Some("soon".to_owned());
    invoked(&world, vec![json!({ "source": "aws.scheduler" })]);
    herald(&function(CONFIG, false), &world, &LAMBDA);
    let given = given(&world);
    assert_eq!(given.len(), 1);
    assert_eq!(given[0].0, "request-1/error");
    assert_eq!(
        given[0].1["errorType"],
        json!("Runtime.UnreadableInvocation")
    );
}

#[test]
fn an_answer_the_runtime_api_refuses_is_followed_by_why_and_one_it_fails_on_stops_the_function() {
    let world = World::default();
    world.state.lock().unwrap().answered = Some(413);
    invoked(&world, vec![json!({ "source": "aws.scheduler" })]);
    herald(&function(CONFIG, false), &world, &LAMBDA);
    let given = given(&world);
    assert_eq!(given.len(), 1);
    assert_eq!(given[0].0, "request-1/error");
    assert_eq!(
        given[0].1["errorMessage"],
        json!("the runtime API refused the function's answer with 413")
    );
    let world = World::default();
    world.state.lock().unwrap().answered = Some(500);
    invoked(
        &world,
        vec![json!({ "source": "aws.scheduler" }), json!({})],
    );
    let run = herald(&function(CONFIG, false), &world, &LAMBDA);
    assert!(
        run.out
            .ends_with("the runtime API answered 500; the function stops\n"),
        "{}",
        run.out
    );
    assert_eq!(world.state.lock().unwrap().invocations.len(), 1);
    let world = World::default();
    world.state.lock().unwrap().failed = Some(500);
    invoked(&world, vec![json!({ "detail": "anything" }), json!({})]);
    let run = herald(&function(CONFIG, false), &world, &LAMBDA);
    assert!(
        run.out
            .ends_with("the runtime API answered 500; the function stops\n"),
        "{}",
        run.out
    );
}

#[test]
fn work_whose_hand_off_times_out_is_done_now_and_an_unread_body_is_not_a_request() {
    let world = World::default();
    world
        .state
        .lock()
        .unwrap()
        .unanswered
        .push("/functions/herald/invocations".to_owned());
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        )],
    );
    let mut unread = webhook();
    unread["isBase64Encoded"] = json!(true);
    unread["body"] = json!("not base64!");
    invoked(&world, vec![webhook(), unread]);
    let run = herald(&function(&hooked(), true), &world, &LAMBDA);
    assert!(
        run.out.contains(
            "the work could not be handed on: https://elsewhere.example did not answer in time: no answer is scripted; it is done now"
        ),
        "{}",
        run.out
    );
    assert!(
        run.out.contains("releases: announced (post)"),
        "{}",
        run.out
    );
    assert_eq!(given(&world)[1].0, "request-2/error");
}

#[test]
fn a_body_that_is_not_text_is_answered_in_base64() {
    let response = http::Response::builder()
        .header("content-type", "application/octet-stream")
        .header("etag", "\"1.0.20\"")
        .body(vec![0xff, 0x00])
        .unwrap();
    assert_eq!(
        replied(response),
        json!({
            "statusCode": 200,
            "headers": { "content-type": "application/octet-stream", "etag": "\"1.0.20\"" },
            "body": "/wA=",
            "isBase64Encoded": true,
        })
    );
}

#[test]
fn a_reply_whose_status_lambda_does_not_answer_with_fails_unwritten() {
    let response = http::Response::builder().status(600).body(Vec::new());
    let failed = crate::lambda::replied(response.unwrap());
    assert_eq!(
        failed.err().map(|failure| failure.kind().to_owned()),
        Some("Runtime.UnwritableResponse".to_owned())
    );
}

#[test]
fn a_reply_with_no_place_for_its_work_asks_its_sender_to_wait() {
    let busy = herald_flows::busy(jiff::SignedDuration::from_secs(30));
    let replied = replied(herald_app::Reached::from(herald_compose::Answer::from(busy)).response);
    assert_eq!(replied["statusCode"], json!(503));
    assert_eq!(replied["headers"]["retry-after"], json!("30"));
}

#[test]
fn a_round_asked_with_its_secret_runs_and_says_what_it_did() {
    let world = World::default();
    let round = json!({
        "version": "2.0",
        "requestContext": { "http": { "method": "POST" } },
        "rawPath": "/round/poll",
        "rawQueryString": "",
        "headers": { "authorization": "Bearer round-secret" },
        "isBase64Encoded": false,
    });
    invoked(&world, vec![round]);
    let mut asking = function(CONFIG, false);
    asking.vars.insert(
        herald_flows::ROUND_SECRET.to_owned(),
        "round-secret".to_owned(),
    );
    let run = herald(&asking, &world, &LAMBDA);
    let given = given(&world);
    assert_eq!(given[0].0, "request-1/response");
    assert_eq!(given[0].1["statusCode"], json!(200));
    assert_eq!(given[0].1["body"], json!("the round ran"));
    assert!(
        run.out.starts_with(
            "AWS_REGION is not set, so the work a request leaves is done before the next request is taken rather than handed to the function again\ncli: stopped: GitHub's repository could not be read: missing field `name` at line 1 column 41."
        ),
        "{}",
        run.out
    );
}

#[test]
fn a_request_that_leaves_no_work_is_answered_and_handed_nothing() {
    let world = World::default();
    let health = |handed: bool, query: &str| {
        let mut event = json!({
            "version": "2.0",
            "requestContext": { "http": { "method": "GET" } },
            "rawPath": "/healthz",
            "rawQueryString": query,
            "headers": {},
            "isBase64Encoded": false,
        });
        if handed {
            event["herald"] = json!("work");
        }
        event
    };
    invoked(&world, vec![health(false, "probe=1"), health(true, "")]);
    herald(&function(CONFIG, true), &world, &LAMBDA);
    let given = given(&world);
    assert_eq!(given[0].0, "request-1/response");
    assert_eq!(given[0].1["statusCode"], json!(200));
    assert_eq!(given[1].0, "request-2/response");
    assert_eq!(given[1].1, json!({}));
    assert_eq!(given.len(), 2);
}

#[test]
fn a_refused_request_is_answered_without_its_reason_and_the_reason_is_said() {
    let world = World::default();
    let mut forged = webhook();
    forged["headers"]["x-hub-signature-256"] = json!("sha256=00");
    invoked(&world, vec![forged]);
    let run = herald(&function(&hooked(), true), &world, &LAMBDA);
    let given = given(&world);
    assert_eq!(given[0].0, "request-1/response");
    assert_eq!(given[0].1["statusCode"], json!(401));
    assert_eq!(
        given[0].1["body"],
        json!("herald does not take this request")
    );
    assert!(run.out.contains("a request was refused: "), "{}", run.out);
}

const ARN: &str = "arn:aws:secretsmanager:eu-west-1:111122223333:secret:herald";

fn managed(config: &str, handing: bool) -> Setup {
    let mut setup = function(config, handing);
    setup.vars.remove("HERALD_WEBHOOK");
    setup
        .vars
        .insert("HERALD_SECRETS_ARN".to_owned(), ARN.to_owned());
    setup
}

#[test]
fn a_secret_held_in_secrets_manager_is_read_once_with_the_role_and_verifies_a_webhook() {
    let world = World::default();
    world.state.lock().unwrap().managed = Some((
        200,
        json!({ "ARN": ARN, "SecretString": r#"{"HERALD_WEBHOOK":"hook-secret"}"# }),
    ));
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        )],
    );
    invoked(&world, vec![webhook()]);
    let run = herald(&managed(&hooked(), true), &world, &LAMBDA);
    assert_eq!(given(&world)[0].1["statusCode"], json!(202), "{}", run.out);
    assert!(
        run.out.contains("releases: announced (post)"),
        "{}",
        run.out
    );
    assert!(!run.out.contains("hook-secret"), "{}", run.out);
    assert_eq!(
        world.state.lock().unwrap().asked_for,
        [(
            "secretsmanager.GetSecretValue".to_owned(),
            json!({ "SecretId": ARN })
        )]
    );
}

#[test]
fn a_secret_secrets_manager_does_not_give_stops_the_function_before_it_takes_an_invocation() {
    let world = World::default();
    world.state.lock().unwrap().managed = Some((
        400,
        json!({ "__type": "ResourceNotFoundException", "message": "not found" }),
    ));
    invoked(&world, vec![webhook()]);
    let run = herald(&managed(&hooked(), true), &world, &LAMBDA);
    assert_eq!(run.code, STOPPED);
    assert!(
        format!("{}{}", run.out, run.err).contains(&format!(
            "the secret {ARN} could not be read: Secrets Manager answered 400, ResourceNotFoundException"
        )),
        "{}{}",
        run.out,
        run.err
    );
    assert_eq!(given(&world), Vec::new());
    let unset = herald(&managed(&hooked(), false), &world, &LAMBDA);
    assert_eq!(unset.code, STOPPED);
    assert!(
        format!("{}{}", unset.out, unset.err).contains(
            "HERALD_SECRETS_ARN names a secret, and AWS_REGION is not set to read it with"
        ),
        "{}{}",
        unset.out,
        unset.err
    );
}

#[test]
fn a_secrets_manager_that_does_not_answer_stops_the_function_saying_so() {
    let world = World::default();
    world
        .state
        .lock()
        .unwrap()
        .unanswered
        .push("secretsmanager.eu-west-1.amazonaws.com/".to_owned());
    invoked(&world, vec![webhook()]);
    let run = herald(&managed(&hooked(), true), &world, &LAMBDA);
    assert_eq!(run.code, STOPPED);
    assert!(
        format!("{}{}", run.out, run.err).contains(&format!(
            "the secret {ARN} could not be read: https://elsewhere.example did not answer in time: no answer is scripted"
        )),
        "{}{}",
        run.out,
        run.err
    );
    assert_eq!(given(&world), Vec::new());
}

#[test]
fn the_shipped_function_may_read_the_one_secret_its_stack_names() {
    let template = include_str!("../../../../deploy/lambda/template.yaml");
    assert!(template.contains("          HERALD_SECRETS_ARN: !Ref Secrets\n"));
    assert!(template.contains(
        "            - Effect: Allow\n              Action: secretsmanager:GetSecretValue\n              Resource: !Ref Secrets\n"
    ));
    assert_eq!(template.matches("secretsmanager:GetSecretValue").count(), 1);
}

#[test]
fn the_root_is_herald_s_page_and_the_mark_is_handed_back_as_base64() {
    use lunarlight_crypto::decode_base64;
    let world = World::default();
    let asked = |path: &str| {
        json!({
            "version": "2.0",
            "requestContext": { "http": { "method": "GET" } },
            "rawPath": path,
            "rawQueryString": "",
            "headers": { "host": "herald.example" },
            "isBase64Encoded": false,
        })
    };
    invoked(&world, vec![asked("/"), asked("/mark.png")]);
    herald(&function(CONFIG, true), &world, &LAMBDA);
    let given = given(&world);
    let page = &given[0].1;
    assert_eq!(page["statusCode"], json!(200));
    assert_eq!(
        page["headers"]["content-type"],
        json!("text/html; charset=utf-8")
    );
    for (name, value) in herald_pages::FRONT_HEADERS {
        assert_eq!(page["headers"][name], json!(value), "{name}");
    }
    assert!(
        page["body"]
            .as_str()
            .unwrap()
            .contains("href=\"/mark.png\""),
        "{page}"
    );
    let mark = &given[1].1;
    assert_eq!(mark["statusCode"], json!(200));
    assert_eq!(mark["headers"]["content-type"], json!("image/png"));
    assert_eq!(mark["isBase64Encoded"], json!(true));
    let body = decode_base64(mark["body"].as_str().unwrap()).unwrap();
    assert_eq!(body, herald_pages::MARK_PNG);
}

#[test]
fn what_no_request_can_be_signed_with_is_said_and_nothing_is_signed() {
    let health = json!({
        "version": "2.0",
        "requestContext": { "http": { "method": "GET" } },
        "rawPath": "/healthz",
        "rawQueryString": "",
        "headers": {},
        "isBase64Encoded": false,
    });
    let region = "AWS_REGION is set, but it is no AWS region; write it as AWS names it, in lower-case ASCII letters, digits and `-`, such as \"eu-west-1\"";
    let endpoint = "AWS_ENDPOINT_URL_LAMBDA or AWS_ENDPOINT_URL names an endpoint for lambda, but it is not an http:// or https:// URL with a host and with no login, query or fragment; give the endpoint's base URL, such as \"http://localhost:8000\"";
    for ((name, value), told) in [
        (("AWS_REGION", Some("eu west")), region),
        (
            ("AWS_ENDPOINT_URL_LAMBDA", Some("localhost:8000")),
            endpoint,
        ),
        (("AWS_ACCESS_KEY_ID", None), "AWS_ACCESS_KEY_ID is not set"),
        (
            ("AWS_SECRET_ACCESS_KEY", None),
            "AWS_SECRET_ACCESS_KEY is not set",
        ),
    ] {
        let world = World::default();
        invoked(&world, vec![health.clone()]);
        let mut unsigned = function(CONFIG, true);
        match value {
            Some(value) => unsigned.vars.insert(name.to_owned(), value.to_owned()),
            None => unsigned.vars.remove(name),
        };
        let run = herald(&unsigned, &world, &LAMBDA);
        assert!(
            run.out.starts_with(&format!(
                "{told}, so the work a request leaves is done before the next request is taken rather than handed to the function again"
            )),
            "{}",
            run.out
        );
        assert_eq!(given(&world)[0].1["statusCode"], json!(200));
    }
}

#[test]
fn a_secrets_manager_no_request_can_be_signed_for_stops_the_function_saying_why() {
    for ((name, value), told) in [
        (
            ("AWS_REGION", "eu west"),
            "HERALD_SECRETS_ARN names a secret, and AWS_REGION is set, but it is no AWS region",
        ),
        (
            ("AWS_ENDPOINT_URL_SECRETS_MANAGER", "localhost:8000"),
            "HERALD_SECRETS_ARN names a secret, and AWS_ENDPOINT_URL_SECRETS_MANAGER or AWS_ENDPOINT_URL names an endpoint for secretsmanager, but it is not an http:// or https:// URL with a host",
        ),
    ] {
        let world = World::default();
        invoked(&world, vec![webhook()]);
        let mut unsigned = managed(&hooked(), true);
        unsigned.vars.insert(name.to_owned(), value.to_owned());
        let run = herald(&unsigned, &world, &LAMBDA);
        assert_eq!(run.code, STOPPED);
        assert!(
            format!("{}{}", run.out, run.err).contains(told),
            "{}{}",
            run.out,
            run.err
        );
        assert_eq!(world.state.lock().unwrap().asked_for, Vec::new());
    }
}

#[test]
fn a_role_whose_key_id_or_token_no_header_can_carry_signs_nothing_and_sends_nothing() {
    let world = World::default();
    discord(
        &world,
        &[(
            "/channels/1566200000000000100/messages",
            200,
            r#"{"id":"1"}"#,
        )],
    );
    invoked(&world, vec![webhook()]);
    let mut handing = function(&hooked(), true);
    handing
        .vars
        .insert("AWS_ACCESS_KEY_ID".to_owned(), "AKID\u{e9}".to_owned());
    let run = herald(&handing, &world, &LAMBDA);
    assert!(
        run.out.contains(
            "the work could not be handed on: the secret AWS_ACCESS_KEY_ID holds a character no header can carry, so no request is signed with it; it is done now"
        ),
        "{}",
        run.out
    );
    assert!(
        run.out.contains("releases: announced (post)"),
        "{}",
        run.out
    );
    assert!(world.state.lock().unwrap().invocations.is_empty());
    let world = World::default();
    invoked(&world, vec![webhook()]);
    let mut reading = managed(&hooked(), true);
    reading
        .vars
        .insert("AWS_SESSION_TOKEN".to_owned(), "session\u{e9}".to_owned());
    let run = herald(&reading, &world, &LAMBDA);
    assert_eq!(run.code, STOPPED);
    assert!(
        format!("{}{}", run.out, run.err).contains(&format!(
            "the secret {ARN} could not be read: the secret AWS_SESSION_TOKEN holds a character no header can carry, so no request is signed with it"
        )),
        "{}{}",
        run.out,
        run.err
    );
    assert_eq!(world.state.lock().unwrap().asked_for, Vec::new());
}
