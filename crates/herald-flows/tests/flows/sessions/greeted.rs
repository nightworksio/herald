//! Each session a destination holds, opened once by doctor and left as soon
//! as its platform takes it up, or named as a gap where it is not.

use herald_flows::{Findings, opened_sessions};

use super::*;

/// How long doctor waits for a session to be taken up.
const WITHIN: Duration = Duration::from_secs(10);

/// The Socket Mode address Slack answers, with the ticket it carries.
const TICKETED: &str = "wss://wss-primary.slack.com/link/?ticket=t-0123&app_id=A1";

fn opening(body: &str) -> Scripted {
    answer("/apps.connections.open", 200, body)
}

fn opened() -> Scripted {
    opening(&json!({ "ok": true, "url": TICKETED }).to_string())
}

fn greeting() -> Received {
    Received::Text(r#"{"type": "hello", "num_connections": 1}"#.to_owned())
}

/// What doctor finds of `kind`'s sessions, its platform answering
/// `answers` and its sockets `sockets`.
async fn found(kind: &str, answers: Answers, sockets: &ScriptedSockets) -> Findings {
    let world = World::new(kind, answers, sockets.clone()).await;
    opened_sessions(&world.connected, sockets, (&Sleeping, WITHIN)).await
}

/// The one reason `findings` give why the session of `destination` is not
/// taken up.
fn why_not(findings: &Findings, destination: &str) -> String {
    assert!(findings.notes.is_empty(), "{findings:?}");
    let whys: Vec<&str> = findings
        .gaps
        .iter()
        .map(|gap| {
            assert_eq!(gap.key, format!("destinations.{destination}.interactions"));
            assert_eq!(
                gap.feature,
                format!("carrying commands over the session of the destination \"{destination}\"")
            );
            gap.why.as_str()
        })
        .collect();
    assert_eq!(whys.len(), 1, "{findings:?}");
    whys.concat()
}

fn taken_up(findings: &Findings, destination: &str) {
    assert!(findings.gaps.is_empty(), "{findings:?}");
    assert_eq!(
        findings.notes,
        [format!(
            "The destination \"{destination}\" opens its session, and its platform takes it up."
        )]
    );
}

#[tokio::test(start_paused = true)]
async fn socket_mode_greeted_by_slack_is_taken_up_and_left_with_nothing_sent() {
    let sockets = ScriptedSockets::opening(vec![Ok(vec![greeting(), envelope("latest")])]);
    let answers = Answers::of(vec![opened()]);
    let findings = found("slack", answers.clone(), &sockets).await;
    taken_up(&findings, "slack");
    assert_eq!(sockets.opened(), [TICKETED]);
    assert!(sockets.sent().is_empty(), "{:?}", sockets.sent());
    assert_eq!(
        answers.seen(),
        ["POST https://slack.com/api/apps.connections.open"]
    );
}

#[tokio::test(start_paused = true)]
async fn an_app_token_slack_refuses_or_scopes_too_narrowly_opens_nothing() {
    for (body, said) in [
        (r#"{"ok": false, "error": "invalid_auth"}"#, "invalid_auth"),
        (
            r#"{"ok": false, "error": "missing_scope", "needed": "connections:write"}"#,
            "missing_scope",
        ),
        (
            r#"{"ok": false, "error": "not_allowed_token_type"}"#,
            "not_allowed_token_type",
        ),
    ] {
        let sockets = ScriptedSockets::default();
        let findings = found("slack", Answers::of(vec![opening(body)]), &sockets).await;
        assert_eq!(
            why_not(&findings, "slack"),
            format!(
                "Slack's Socket Mode could not be opened: Slack opened no Socket Mode connection: {said}"
            )
        );
        assert!(sockets.opened().is_empty(), "{:?}", sockets.opened());
    }
    let findings = found("slack", Answers::default(), &ScriptedSockets::default()).await;
    assert_eq!(
        why_not(&findings, "slack"),
        "Slack's Socket Mode could not be opened: https://slack.com/api/apps.connections.open broke off before it answered: no answer is scripted"
    );
    let sockets = ScriptedSockets::default();
    let refused = Answers::of(vec![answer("/apps.connections.open", 401, "{}")]);
    let findings = found("slack", refused, &sockets).await;
    assert_eq!(
        why_not(&findings, "slack"),
        "Slack's Socket Mode could not be opened: the credential was refused, answering 401"
    );
}

#[tokio::test(start_paused = true)]
async fn socket_mode_slack_does_not_greet_in_time_or_closes_is_a_gap_naming_neither_token_nor_ticket()
 {
    let cases = [
        (
            Ok(vec![envelope("latest")]),
            "it was not taken up within 10s".to_owned(),
        ),
        (
            Ok(vec![Received::Heard, Received::Closed(Some(1000))]),
            "the connection was closed before it was taken up".to_owned(),
        ),
        (
            Ok(vec![Received::Text(
                r#"{"type": "disconnect", "reason": "refresh_requested"}"#.to_owned(),
            )]),
            "the connection was closed before it was taken up".to_owned(),
        ),
        (
            Ok(vec![Received::Text(
                r#"{"type": "disconnect", "reason": "link_disabled"}"#.to_owned(),
            )]),
            "Slack turned Socket Mode off for the app, so its commands cannot be carried; turn Socket Mode on in the app's settings".to_owned(),
        ),
        (
            Err(herald_testing::late()),
            herald_testing::late().to_string(),
        ),
    ];
    for (connection, said) in cases {
        let sockets = ScriptedSockets::opening(vec![connection]);
        let findings = found("slack", Answers::of(vec![opened()]), &sockets).await;
        let why = why_not(&findings, "slack");
        assert_eq!(
            why,
            format!("Slack's Socket Mode could not be opened: {said}")
        );
        assert!(
            !why.contains("app-token") && !why.contains("ticket"),
            "{why}"
        );
        assert!(sockets.sent().is_empty(), "{:?}", sockets.sent());
        let mosts: Vec<_> = sockets
            .handshakes()
            .iter()
            .map(|shake| shake.most)
            .collect();
        assert_eq!(mosts, [64 << 20]);
    }
}

#[tokio::test(start_paused = true)]
async fn socket_mode_slack_answers_outside_its_domains_is_never_opened() {
    let sockets = ScriptedSockets::default();
    let elsewhere = opening(r#"{"ok": true, "url": "wss://slack.example/link/?ticket=t"}"#);
    let findings = found("slack", Answers::of(vec![elsewhere]), &sockets).await;
    let why = why_not(&findings, "slack");
    assert!(
        why.starts_with("Slack's Socket Mode could not be opened: Slack opened a Socket Mode connection on a host outside slack.com"),
        "{why}"
    );
    assert!(!why.contains("ticket"), "{why}");
    assert!(sockets.opened().is_empty(), "{:?}", sockets.opened());
}

#[tokio::test(start_paused = true)]
async fn the_gateway_is_taken_up_once_it_identifies_and_discord_is_ready() {
    let sockets = ScriptedSockets::opening(vec![Ok(vec![hello(60_000), ready()])]);
    let findings = found("discord", Answers::default(), &sockets).await;
    taken_up(&findings, "discord");
    assert_eq!(sent(&sockets), [2]);
}

#[tokio::test(start_paused = true)]
async fn a_gateway_that_takes_no_identify_or_closes_for_good_is_a_gap() {
    let refusing =
        ScriptedSockets::opening(vec![Ok(vec![hello(60_000), ready()])]).refusing_after(0);
    let findings = found("discord", Answers::default(), &refusing).await;
    assert_eq!(
        why_not(&findings, "discord"),
        "Discord's gateway could not be reached: wss://gateway.discord.gg/?[REDACTED] broke off before it answered: the connection refuses what is sent"
    );
    let closing = ScriptedSockets::opening(vec![Ok(vec![Received::Closed(Some(4014))])]);
    let findings = found("discord", Answers::default(), &closing).await;
    assert_eq!(
        why_not(&findings, "discord"),
        "Discord's gateway could not be reached: Discord's gateway closed the connection with 4014, which reconnecting cannot help: check the bot token and the application's intents"
    );
}

#[tokio::test(start_paused = true)]
async fn a_sync_the_homeserver_answers_is_taken_up_and_a_refused_or_unreached_one_is_a_gap() {
    let answers = Answers::of(vec![answer("sync?timeout=0", 200, &synced("s1", "hi"))]);
    let findings = found("matrix", answers, &ScriptedSockets::default()).await;
    taken_up(&findings, "matrix");
    let refused = Answers::of(vec![answer(
        "sync?timeout=0",
        401,
        r#"{"errcode": "M_UNKNOWN_TOKEN"}"#,
    )]);
    let findings = found("matrix", refused, &ScriptedSockets::default()).await;
    assert!(
        why_not(&findings, "matrix").ends_with(": the credential was refused, answering 401"),
        "{findings:?}"
    );
    let findings = found("matrix", Answers::default(), &ScriptedSockets::default()).await;
    let why = why_not(&findings, "matrix");
    assert!(
        why.starts_with(
            "the homeserver could not be synced: https://matrix.example/_matrix/client/v3/sync?[REDACTED] broke off before it answered: no answer is scripted"
        ),
        "{why}"
    );
}
