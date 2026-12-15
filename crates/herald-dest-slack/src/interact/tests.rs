use herald_core::Replies;
use lunarlight_http::Headers;

use super::*;
use crate::Domain;

const HOOK: &str = "https://hooks.slack.com/commands/T1/2/abc";

fn interactions(extra: &str) -> Interactions {
    serde_json::from_str(&format!(
        r#"{{"signing": {{"secret": "HERALD_SLACK_SIGNING"}}{extra}}}"#
    ))
    .unwrap()
}

fn interacting(extra: &str) -> Interacting {
    Interacting::new(interactions(extra), None)
}

fn destination() -> DestinationName {
    DestinationName::new("slack")
}

fn form(text: &str) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .append_pair("command", "/herald")
        .append_pair("text", text)
        .append_pair("channel_id", "C0123456789")
        .append_pair("user_id", "U0123456789")
        .append_pair("response_url", HOOK)
        .finish()
}

fn received(body: &str) -> Result<Received, UnreadCommand> {
    interacting("").received(&destination(), body.as_bytes())
}

fn asked(text: &str) -> Asked {
    match received(&form(text)) {
        Ok(Received::Asked { asked, replying }) => {
            assert_eq!(replying.url.expose(), HOOK);
            *asked
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_slash_command_is_read_with_its_project_and_share() {
    assert_eq!(
        asked("latest herald share"),
        Asked {
            destination: destination(),
            place: Place::new("C0123456789"),
            user: "U0123456789".to_owned(),
            command: Command::Latest,
            project: Some("herald".to_owned()),
            share: true,
            toggles: false,
            member: None,
        }
    );
    let plain = asked("Subscribe");
    assert_eq!(
        (plain.command, plain.project, plain.share),
        (Command::Subscribe, None, false)
    );
    let shared = asked("changelog SHARE");
    assert_eq!((shared.project, shared.share), (None, true));
    let named = asked("unsubscribe gate");
    assert_eq!(
        (named.project.as_deref(), named.share),
        (Some("gate"), false)
    );
}

#[test]
fn a_command_herald_cannot_read_is_answered_with_its_usage() {
    for text in ["", "deploy", "latest a b", "latest a b share"] {
        assert_eq!(received(&form(text)), Ok(Received::Usage), "{text}");
    }
    assert_eq!(
        serde_json::from_str::<Value>(
            &interacting(r#", "commands": ["latest", "changelog"]"#).usage()
        )
        .unwrap(),
        json!({
            "response_type": "ephemeral",
            "text": "Give /herald latest | changelog with a project, and share to show the answer to the channel.",
        })
    );
}

#[test]
fn another_slash_command_is_ignored_and_a_form_without_one_unread() {
    let other = form("latest").replace("%2Fherald", "%2Fdeploy");
    assert_eq!(received(&other), Ok(Received::Ignored));
    assert_eq!(received("text=latest"), Err(UnreadCommand::NotACommand));
}

#[test]
fn slack_checking_the_endpoint_s_certificate_is_answered_and_nothing_more() {
    assert_eq!(received("ssl_check=1&token=t"), Ok(Received::Ignored));
    assert_eq!(received("ssl_check=0"), Err(UnreadCommand::NotACommand));
}

#[test]
fn a_command_missing_its_place_or_answered_elsewhere_than_slack_is_unread() {
    for (field, value) in [
        ("channel_id", "C0123456789"),
        ("user_id", "U0123456789"),
        (
            "response_url",
            "https%3A%2F%2Fhooks.slack.com%2Fcommands%2FT1%2F2%2Fabc",
        ),
    ] {
        let missing = form("latest").replace(&format!("&{field}={value}"), "");
        assert_eq!(received(&missing), Err(UnreadCommand::Unplaced), "{field}");
        let empty = form("latest").replace(&format!("&{field}={value}"), &format!("&{field}="));
        assert_eq!(received(&empty), Err(UnreadCommand::Unplaced), "{field}");
    }
    let elsewhere = form("latest").replace("hooks.slack.com", "evil.example");
    assert_eq!(received(&elsewhere), Err(UnreadCommand::Unplaced));
    let lookalike = form("latest").replace("hooks.slack.com%2F", "hooks.slack.com.evil.example%2F");
    assert_eq!(received(&lookalike), Err(UnreadCommand::Unplaced));
}

fn payload(value: &Value) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .append_pair("payload", &value.to_string())
        .finish()
}

fn pressed(action: &str) -> Value {
    json!({
        "type": "block_actions",
        "user": { "id": "U0123456789" },
        "channel": { "id": "C0123456789" },
        "response_url": HOOK,
        "actions": [{ "action_id": action, "value": "herald" }],
    })
}

fn offer_pressed(action: &str) -> Value {
    json!({
        "type": "block_actions",
        "team": { "id": "T0123456789" },
        "user": { "id": "U0123456789" },
        "channel": { "id": "C0123456789" },
        "container": { "type": "message", "message_ts": "1793448000.000100" },
        "response_url": HOOK,
        "actions": [{ "action_id": action }],
    })
}

#[test]
fn a_press_of_a_button_that_acts_names_its_offer_post_workspace_and_presser() {
    let offered = herald_core::Offered {
        verb: herald_core::Verb::Review,
        id: herald_core::OfferId::drawn([3; herald_core::OFFER_BYTES]),
        snoozes: None,
    };
    let Ok(Received::Pressed { pressed, replying }) =
        received(&payload(&offer_pressed(&offered.button())))
    else {
        panic!("a press of an offer is pressed");
    };
    assert_eq!(
        *pressed,
        Pressed {
            destination: destination(),
            workspace: Some("T0123456789".to_owned()),
            place: Place::new("C0123456789"),
            message: "1793448000.000100".to_owned(),
            user: "U0123456789".to_owned(),
            button: offered.pressing(herald_core::Stage::Pressed),
        }
    );
    assert_eq!(replying.url.expose(), HOOK);
    let mut teamless = offer_pressed(&offered.button());
    teamless["team"] = Value::Null;
    let Ok(Received::Pressed { pressed, .. }) = received(&payload(&teamless)) else {
        panic!("an org-installed app's press is read");
    };
    assert_eq!(pressed.workspace, None);
    for key in ["container", "user", "channel", "response_url"] {
        let mut unplaced = offer_pressed(&offered.button());
        unplaced.as_object_mut().unwrap().remove(key);
        assert_eq!(
            received(&payload(&unplaced)),
            Err(UnreadCommand::Unplaced),
            "{key}"
        );
    }
    let mut elsewhere = offer_pressed(&offered.button());
    elsewhere["response_url"] = json!("https://example.org/commands/T1/2/abc");
    assert_eq!(received(&payload(&elsewhere)), Err(UnreadCommand::Unplaced));
    let mut blank = offer_pressed(&offered.button());
    blank["container"]["message_ts"] = json!("");
    assert_eq!(received(&payload(&blank)), Err(UnreadCommand::Unplaced));
}

#[test]
fn a_press_in_an_organization_the_destination_names_is_bound_to_it_and_its_installed_workspace() {
    let offered = herald_core::Offered {
        verb: herald_core::Verb::Review,
        id: herald_core::OfferId::drawn([3; herald_core::OFFER_BYTES]),
        snoozes: None,
    };
    let workspace = |team: Option<&str>, value: &Value| match interacting("")
        .in_enterprise(Some("E0123456789"), team)
        .received(&destination(), payload(value).as_bytes())
    {
        Ok(Received::Pressed { pressed, .. }) => pressed.workspace,
        other => panic!("{other:?}"),
    };
    let mut org_installed = offer_pressed(&offered.button());
    org_installed["team"] = Value::Null;
    org_installed["enterprise"] = json!({ "id": "E0123456789" });
    org_installed["user"]["team_id"] = json!("E0123456789");
    assert_eq!(
        workspace(Some("T0123456789"), &org_installed),
        Some("E0123456789/T0123456789".to_owned())
    );
    assert_eq!(workspace(None, &org_installed), None);
    let mut workspace_installed = org_installed.clone();
    workspace_installed["team"] = json!({ "id": "T0987654321" });
    assert_eq!(
        workspace(Some("T0123456789"), &workspace_installed),
        Some("E0123456789/T0987654321".to_owned())
    );
    let mut unorganized = org_installed.clone();
    unorganized["enterprise"] = Value::Null;
    assert_eq!(workspace(Some("T0123456789"), &unorganized), None);
    let mut blank = org_installed.clone();
    blank["enterprise"]["id"] = json!("");
    assert_eq!(workspace(Some("T0123456789"), &blank), None);
    assert_eq!(
        workspace(Some("T0123456789"), &offer_pressed(&offered.button())),
        None
    );
}

#[test]
fn a_subscribe_button_press_toggles_and_other_presses_are_ignored() {
    let Ok(Received::Asked { asked, .. }) = received(&payload(&pressed(SUBSCRIBE))) else {
        panic!("a press is asked");
    };
    assert_eq!(asked.command, Command::Subscribe);
    assert_eq!(asked.project.as_deref(), Some("herald"));
    assert!(asked.toggles);
    assert_eq!(received(&payload(&pressed("other"))), Ok(Received::Ignored));
    let mut submission = pressed(SUBSCRIBE);
    submission["type"] = json!("view_submission");
    assert_eq!(received(&payload(&submission)), Ok(Received::Ignored));
    let mut actionless = pressed(SUBSCRIBE);
    actionless.as_object_mut().unwrap().remove("actions");
    assert_eq!(received(&payload(&actionless)), Ok(Received::Ignored));
    let mut unplaced = pressed(SUBSCRIBE);
    unplaced.as_object_mut().unwrap().remove("channel");
    assert_eq!(received(&payload(&unplaced)), Err(UnreadCommand::Unplaced));
    assert_eq!(
        received("payload=not%20json"),
        Err(UnreadCommand::NotACommand)
    );
}

#[test]
fn an_answer_is_one_message_of_sections_seen_by_the_asker_unless_public() {
    let replying = Replying {
        url: Secret::named("the command's response URL", HOOK),
    };
    let parts = ["*one*".to_owned(), "two".to_owned()];
    let answer = interacting("").answered(&replying, &parts, false);
    assert_eq!(answer.method, Method::Post);
    assert_eq!(answer.url.expose().as_str(), HOOK);
    assert_eq!(
        answer
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.redacted()))
            .collect::<Vec<_>>(),
        [
            ("Content-Type", "application/json; charset=utf-8".to_owned()),
            ("User-Agent", herald_core::itself::USER_AGENT.to_owned()),
        ]
    );
    assert!(!answer.url.redacted().contains("abc"));
    assert_eq!(
        serde_json::from_slice::<Value>(&answer.body).unwrap(),
        json!({
            "response_type": "ephemeral",
            "replace_original": false,
            "text": "*one*",
            "blocks": [
                { "type": "section", "text": { "type": "mrkdwn", "text": "*one*" } },
                { "type": "section", "text": { "type": "mrkdwn", "text": "two" } },
            ],
        })
    );
    let public = interacting("").answered(&replying, &[], true);
    let body = serde_json::from_slice::<Value>(&public.body).unwrap();
    assert_eq!(body["response_type"], "in_channel");
    assert_eq!(body["text"], "");
    let many: Vec<String> = (0..60).map(|n| n.to_string()).collect();
    let capped = interacting("").answered(&replying, &many, false);
    assert_eq!(
        serde_json::from_slice::<Value>(&capped.body).unwrap()["blocks"]
            .as_array()
            .map(Vec::len),
        Some(50)
    );
}

#[test]
fn the_subscribe_block_holds_one_button_valued_by_its_project() {
    assert_eq!(
        subscribe_block("herald", "Subscribe"),
        json!({
            "type": "actions",
            "elements": [{
                "type": "button",
                "action_id": "herald_subscribe",
                "value": "herald",
                "text": { "type": "plain_text", "text": "Subscribe" },
            }],
        })
    );
}

#[test]
fn slack_taking_an_answer_or_not_is_read_from_its_status() {
    let answer =
        |status, body: &str| Response::new(status, Headers::new(), body.as_bytes().to_vec());
    assert_eq!(accepted(&answer(200, "ok")), Ok(()));
    assert_eq!(
        accepted(&answer(404, "expired_url")),
        Err(
            "Slack refused it with 404: expired_url; check the names and ids the config gives"
                .to_owned()
        )
    );
    assert_eq!(
        accepted(&answer(500, "")),
        Err("Slack refused it with 500".to_owned())
    );
    let long = "x".repeat(1000);
    assert_eq!(
        accepted(&answer(502, &long)),
        Err(format!("Slack refused it with 502: {}", "x".repeat(200)))
    );
}

#[test]
fn the_destination_says_where_it_reaches_and_how_it_answers() {
    let plain = interacting(r#", "replies": "public""#);
    assert_eq!(plain.api(), "https://slack.com/api");
    assert_eq!(plain.hooks(), "https://hooks.slack.com");
    assert_eq!(plain.via(), Via::Http);
    assert_eq!(
        interacting(r#", "domains": ["proxy.example"]"#).session_domains(),
        [Domain::Slack.host(), "proxy.example"]
    );
    assert_eq!(
        plain.signing().map(|secret| secret.secret.as_str()),
        Some("HERALD_SLACK_SIGNING")
    );
    assert_eq!(plain.app(), None);
    assert_eq!(plain.answering().replies, Replies::Public);
    let socket = interacting(r#", "via": "socket", "app": {"secret": "HERALD_SLACK_APP"}"#);
    assert_eq!(socket.via(), Via::Socket);
    assert_eq!(
        socket.app().map(|secret| secret.secret.as_str()),
        Some("HERALD_SLACK_APP")
    );
    let recorded = Interacting::new(interactions(""), Some("http://127.0.0.1:9/"));
    assert_eq!(recorded.api(), "http://127.0.0.1:9");
    assert_eq!(recorded.hooks(), "http://127.0.0.1:9");
    assert_eq!(
        UnreadCommand::NotACommand.to_string(),
        "the body is neither a Slack command nor a button press"
    );
    assert_eq!(
        UnreadCommand::Unplaced.to_string(),
        "the request names no channel, member or Slack response URL of its own"
    );
}

#[test]
fn the_manifest_points_the_command_and_buttons_at_herald_or_opens_socket_mode() {
    let posted: Value = serde_json::from_str(
        &interacting(r#", "commands": ["latest"]"#)
            .manifest("slack", Some("https://herald.example/")),
    )
    .unwrap();
    let command = &posted["features"]["slash_commands"][0];
    assert_eq!(command["command"], "/herald");
    assert_eq!(command["url"], "https://herald.example/interactions/slack");
    assert_eq!(command["usage_hint"], "latest [project] [share]");
    assert_eq!(
        posted["settings"]["interactivity"],
        json!({ "is_enabled": true, "request_url": "https://herald.example/interactions/slack" })
    );
    assert_eq!(posted["settings"]["socket_mode_enabled"], false);
    assert_eq!(posted["oauth_config"]["scopes"]["bot"][3], "commands");
    let socket: Value = serde_json::from_str(&interacting("").manifest("slack", None)).unwrap();
    assert_eq!(socket["settings"]["socket_mode_enabled"], true);
    assert_eq!(
        socket["settings"]["interactivity"],
        json!({ "is_enabled": true })
    );
    assert_eq!(socket["features"]["slash_commands"][0].get("url"), None);
}

#[test]
fn the_manifest_names_the_app_and_its_bot_as_the_config_says_or_herald() {
    let named = |extra: &str| -> Value {
        serde_json::from_str(&interacting(extra).manifest("slack", None)).unwrap()
    };
    let unnamed = named("");
    assert_eq!(unnamed["display_information"]["name"], "herald");
    assert_eq!(unnamed["features"]["bot_user"]["display_name"], "herald");
    let acme = named(r#", "name": "acme-releases""#);
    assert_eq!(acme["display_information"]["name"], "acme-releases");
    assert_eq!(
        acme["features"]["bot_user"]["display_name"],
        "acme-releases"
    );
}

#[test]
fn an_answer_to_a_command_of_another_kind_is_no_request() {
    let foreign = herald_kinds::Replying::new(0_u8);
    assert_eq!(
        herald_kinds::Interacts::answered(&interacting(""), &foreign, &[], false),
        Vec::new()
    );
}

#[test]
fn a_button_that_acts_names_its_offer_and_each_but_review_opens_slack_s_confirm_dialog() {
    let offered = |verb, byte| herald_core::Offered {
        verb,
        id: herald_core::OfferId::drawn([byte; herald_core::OFFER_BYTES]),
        snoozes: None,
    };
    let review = offered(herald_core::Verb::Review, 3);
    let rerun = offered(herald_core::Verb::Rerun, 4);
    let acts = herald_core::Acts {
        target: herald_core::Target {
            host: "github.com".to_owned(),
            repository: "acme/wid_get".to_owned(),
            number: 7,
            head: Some("0123456789abcdef".to_owned()),
            page: "https://github.com/acme/wid_get/pull/7/files".to_owned(),
            source: None,
            rule: None,
            job: Some(herald_core::PlannedJob {
                run: "11".to_owned(),
                job: "12".to_owned(),
            }),
        },
        offered: vec![rerun.clone(), review.clone()],
        lasts: herald_core::OFFER_LASTS,
        confirm: herald_core::Confirm::SignIn,
    };
    assert_eq!(
        acts_block(&acts, &Wording::default()),
        json!({ "type": "actions", "elements": [
            {
                "type": "button",
                "action_id": rerun.button(),
                "text": { "type": "plain_text", "text": "Re-run" },
                "confirm": {
                    "title": { "type": "plain_text", "text": "Act on the forge?" },
                    "text": { "type": "plain_text", "text": "acme/wid_get#7 at 0123456: herald will re-run its failed job 12 once." },
                    "confirm": { "type": "plain_text", "text": "Confirm" },
                    "deny": { "type": "plain_text", "text": "Cancel" },
                },
            },
            {
                "type": "button",
                "action_id": review.button(),
                "text": { "type": "plain_text", "text": "Review" },
            },
        ] })
    );
}

#[test]
fn an_answer_to_a_press_carries_its_button_after_its_sections_for_the_presser_alone() {
    let replying = Replying {
        url: Secret::named("the press's response URL", HOOK),
    };
    let button = herald_core::AnswerButton {
        id: "herald:rerun:x:done".to_owned(),
        label: "Done".to_owned(),
    };
    let many: Vec<String> = (0..60).map(|n| n.to_string()).collect();
    let answer = interacting("").answered_with(&replying, &many, &button);
    let body = serde_json::from_slice::<Value>(&answer.body).unwrap();
    let blocks = body["blocks"].as_array().unwrap();
    assert_eq!(
        (body["response_type"].as_str(), blocks.len()),
        (Some("ephemeral"), 50)
    );
    assert_eq!(
        blocks[49],
        json!({ "type": "actions", "elements": [{
            "type": "button",
            "action_id": "herald:rerun:x:done",
            "style": "primary",
            "text": { "type": "plain_text", "text": "Done" },
        }] })
    );
    let kinds = herald_kinds::Replying::new(replying);
    let parts = [herald_core::Text {
        body: "one".to_owned(),
        html: None,
    }];
    let sent = herald_kinds::Interacts::answered_with(&interacting(""), &kinds, &parts, &button);
    assert_eq!(sent.len(), 1);
    let foreign = herald_kinds::Replying::new(0_u8);
    assert_eq!(
        herald_kinds::Interacts::answered_with(&interacting(""), &foreign, &parts, &button),
        Vec::new()
    );
}

#[test]
fn a_press_of_an_answer_s_done_names_no_post_and_is_read_without_one() {
    let offered = herald_core::Offered {
        verb: herald_core::Verb::Rerun,
        id: herald_core::OfferId::drawn([3; herald_core::OFFER_BYTES]),
        snoozes: None,
    };
    let done = offered.pressing(herald_core::Stage::Done);
    let mut ephemeral = offer_pressed(&done.id());
    ephemeral.as_object_mut().unwrap().remove("container");
    let Ok(Received::Pressed { pressed, .. }) = received(&payload(&ephemeral)) else {
        panic!("a Done press is read");
    };
    assert_eq!((pressed.button, pressed.message.as_str()), (done, ""));
}
