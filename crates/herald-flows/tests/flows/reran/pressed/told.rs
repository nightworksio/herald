//! A press's step told in one line where the route that made the post
//! says, naming the presser's forge login where the route is private or
//! says `act_says_login`, and a line that cannot be told left for the log
//! while the step stands (ADR-0098 decision 11, ADR-0108).

use super::*;

const POST_MESSAGE: &str = "https://slack.com/api/chat.postMessage";

/// The config with a Slack route offering Re-run in the post's channel,
/// private where `private`, with `extra` on the route.
fn routing(private: bool, extra: &str) -> Config {
    let text = format!(
        "{}\n[[routes]]\nid = \"plans\"\nsources = [\"flaky\"]\ndestination = \"team\"\ntemplate = \"t\"\nchannel = \"{CHANNEL}\"\nprivate = {private}\nact = [\"rerun\"]\n{extra}\n[templates.t]\ntitle = \"{{{{ event.title }}}}\"\nbody = \"{{{{ event.body }}}}\"\n",
        config_text("octocat")
    );
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

/// The config with a route offering Re-run in the same channel before the
/// private route `plans`, neither private nor telling any step.
fn shared() -> Config {
    let other = format!(
        "[[routes]]\nid = \"other\"\nsources = [\"flaky\"]\ndestination = \"team\"\ntemplate = \"t\"\nchannel = \"{CHANNEL}\"\nprivate = false\nact = [\"rerun\"]\nact_line = \"none\"\n"
    );
    let text = format!(
        "{}\n{other}[[routes]]\nid = \"plans\"\nsources = [\"flaky\"]\ndestination = \"team\"\ntemplate = \"t\"\nchannel = \"{CHANNEL}\"\nprivate = true\nact = [\"rerun\"]\n[templates.t]\ntitle = \"{{{{ event.title }}}}\"\nbody = \"{{{{ event.body }}}}\"\n",
        config_text("octocat")
    );
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

/// A Re-run press under `config` signed in and finished, Slack answering
/// the line with `told`; the Done press's answer and the script.
fn finished(config: &Config, told: (u16, &serde_json::Value)) -> (Answer, Script) {
    let store = held(&offer(Confirm::SignIn));
    answered(
        (config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    let script = scripted(&[
        token(),
        granted(true),
        planned(),
        checked("h1", 1),
        vec![(CALL, 201, String::new())],
        vec![(POST_MESSAGE, told.0, told.1.to_string())],
    ]);
    let answer = answered(
        (config, &store),
        &script,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(answer.said, "The job 420 of o\\/open#1 is re-run.");
    (answer, script)
}

/// The line `script` was sent in the post's thread.
fn line(script: &Script) -> serde_json::Value {
    let seen = script.seen();
    let at = seen
        .iter()
        .position(|line| line.ends_with(POST_MESSAGE))
        .unwrap_or_else(|| panic!("{seen:?}"));
    serde_json::from_slice(&script.bodies()[at]).unwrap()
}

fn landed() -> serde_json::Value {
    json!({ "ok": true, "ts": "1793448000.000300" })
}

#[test]
fn a_private_route_tells_the_step_in_the_post_s_thread_naming_the_presser_s_login() {
    let (answer, script) = finished(&routing(true, ""), (200, &landed()));
    assert_eq!(answer.trouble, None);
    let told = line(&script);
    assert_eq!(told["channel"], CHANNEL);
    assert_eq!(told["thread_ts"], POSTED);
    assert_eq!(
        told["text"],
        "The job 420 of o/open#1 is re-run. Pressed by octocat."
    );
    assert_eq!(told.get("reply_broadcast"), None);
}

#[test]
fn a_route_not_said_private_names_the_login_only_where_it_says_act_says_login() {
    let (_, script) = finished(&routing(false, ""), (200, &landed()));
    assert_eq!(
        line(&script)["text"],
        "The job 420 of o/open#1 is re-run. Pressed by a maintainer."
    );
    let (_, script) = finished(&routing(false, "act_says_login = true"), (200, &landed()));
    assert_eq!(
        line(&script)["text"],
        "The job 420 of o/open#1 is re-run. Pressed by octocat."
    );
}

#[test]
fn a_line_the_destination_refuses_or_never_answers_is_left_for_the_log_and_the_step_stands() {
    let refused = json!({ "ok": false, "error": "not_in_channel" });
    let (answer, _) = finished(&routing(true, ""), (400, &refused));
    assert!(
        answer.trouble.as_deref().is_some_and(
            |trouble| trouble.starts_with("the line telling the step was not posted: ")
        ),
        "{answer:?}"
    );
    let (answer, _) = finished(&routing(true, ""), (0, &json!("refused")));
    assert!(
        answer.trouble.as_deref().is_some_and(
            |trouble| trouble.starts_with("the line telling the step was not posted: ")
        ),
        "{answer:?}"
    );
    let (answer, _) = finished(&routing(true, ""), (503, &json!({ "ok": false })));
    assert!(
        answer
            .trouble
            .as_deref()
            .is_some_and(|trouble| trouble.starts_with(
                "the line telling the step was not posted: the destination asked to wait "
            )),
        "{answer:?}"
    );
}

#[test]
fn a_route_whose_act_line_says_channel_also_sends_the_line_to_the_channel() {
    let (answer, script) = finished(&routing(true, "act_line = \"channel\""), (200, &landed()));
    assert_eq!(answer.trouble, None);
    assert_eq!(line(&script)["reply_broadcast"], true);
}

#[test]
fn a_route_whose_act_line_says_none_tells_nothing() {
    let (answer, script) = finished(&routing(true, "act_line = \"none\""), (200, &landed()));
    assert_eq!(answer.trouble, None);
    assert!(
        !script
            .seen()
            .iter()
            .any(|seen| seen.ends_with(POST_MESSAGE)),
        "{:?}",
        script.seen()
    );
}

#[test]
fn the_route_that_made_the_post_tells_its_step_though_another_shares_its_channel() {
    let (answer, script) = finished(&shared(), (200, &landed()));
    assert_eq!(answer.trouble, None);
    assert_eq!(
        line(&script)["text"],
        "The job 420 of o/open#1 is re-run. Pressed by octocat."
    );
}
