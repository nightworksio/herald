use std::num::NonZeroU64;

use jiff::Timestamp;

use super::*;

fn named(secret: &str) -> SecretRef {
    SecretRef {
        secret: secret.to_owned(),
    }
}

#[test]
fn a_write_credential_is_one_token_or_one_app_by_its_name() {
    let token = Write {
        token: Some(named("HERALD_MERGE")),
        app: None,
        installation: None,
    };
    let app = Write {
        token: None,
        app: Some("merger".to_owned()),
        installation: NonZeroU64::new(7),
    };
    assert_eq!(token.check(), Ok(()));
    assert_eq!(app.check(), Ok(()));
    let one =
        "a write credential is a token or a GitHub App, one of them; give write.token or write.app";
    let both = Write {
        token: Some(named("HERALD_MERGE")),
        ..app.clone()
    };
    let neither = Write {
        app: None,
        ..app.clone()
    };
    assert_eq!(both.check(), Err(one.to_owned()));
    assert_eq!(neither.check(), Err(one.to_owned()));
    assert_eq!(
        Write {
            installation: NonZeroU64::new(7),
            ..token
        }
        .check(),
        Err("write.installation names the App's installation a token is minted for; give write.app, or remove write.installation".to_owned())
    );
    assert_eq!(
        Write {
            app: Some("Merger".to_owned()),
            ..app
        }
        .check(),
        Err(
            "\"Merger\" is not an App's name; give the name of its [github_apps.<name>] table"
                .to_owned()
        )
    );
}

#[test]
fn only_a_merge_and_a_squash_take_a_message_of_herald_s_choosing() {
    for (method, name, messaged) in [
        (Method::Merge, "merge", true),
        (Method::Squash, "squash", true),
        (Method::Rebase, "rebase", false),
        (Method::FastForward, "fast-forward", false),
        (Method::Repository, "repository", false),
    ] {
        assert_eq!(method.name(), name);
        assert_eq!(method.messaged(), messaged, "{name}");
    }
}

#[test]
fn a_queue_is_the_forge_s_entered_by_the_herald_merge_label_and_waits_two_hours_by_default() {
    assert_eq!(Runs::default(), Runs::Forge);
    assert_eq!(Runs::Forge.name(), "forge");
    assert_eq!(Runs::Herald.name(), "herald");
    assert_eq!(Updated::Signed.name(), "signed");
    assert_eq!(Updated::Never.name(), "never");
    assert_eq!(Updated::Approved.name(), "approved");
    assert_eq!(Enter::default(), Enter::Label("herald:merge".to_owned()));
    assert_eq!(Message::default(), Message::Forge);
    assert_eq!(AppliedBy::default(), AppliedBy::Command);
    assert_eq!(
        [AppliedBy::Command, AppliedBy::Server, AppliedBy::Rounds].map(AppliedBy::name),
        ["command", "server", "rounds"]
    );
    assert_eq!(WAIT, SignedDuration::from_secs(7_200));
    assert_eq!(Update::Merge.name(), "merge");
    assert_eq!(Update::Rebase.name(), "rebase");
}

#[test]
fn each_gesture_is_named_as_an_event_says_it_entered_by_and_kept_by_its_maker() {
    for (entered_by, name, made) in [
        (EnteredBy::Label, "label", Made::Forge),
        (EnteredBy::Comment, "comment", Made::Forge),
        (EnteredBy::Chat, "chat", Made::Chat),
        (EnteredBy::Rule("deps".to_owned()), "rule:deps", Made::Rule),
    ] {
        assert_eq!(entered_by.name(), name);
        assert_eq!(entered_by.made(), made, "{name}");
    }
}

#[test]
fn a_queue_is_entered_by_one_gesture_or_any_of_a_list_and_by_nothing_else() {
    let enters = |written: serde_json::Value| {
        serde_json::from_value::<Enters>(written).map_err(|error| error.to_string())
    };
    assert_eq!(
        enters(serde_json::json!({ "label": "ship" })),
        Ok(Enters(vec![Enter::Label("ship".to_owned())]))
    );
    assert_eq!(
        enters(serde_json::json!([{ "comment": "/merge" }, { "chat": true }])),
        Ok(Enters(vec![
            Enter::Comment("/merge".to_owned()),
            Enter::Chat(true)
        ]))
    );
    assert_eq!(
        enters(serde_json::json!(7)),
        Err("invalid type: integer `7`, expected a gesture, or a list of gestures".to_owned())
    );
}

#[test]
fn a_queue_s_gestures_are_written_as_one_gesture_or_a_list_of_them() {
    let schema = serde_json::to_value(schemars::schema_for!(Enters)).unwrap();
    let one = serde_json::json!({ "$ref": "#/$defs/Enter" });
    assert_eq!(
        schema["anyOf"],
        serde_json::json!([one, { "type": "array", "items": one }])
    );
    assert!(schema["$defs"]["Enter"].is_object());
}

#[test]
fn a_flight_s_lease_holds_the_branch_from_other_gestures_until_it_ends_or_is_released() {
    let key = FlightKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
        branch: "main".to_owned(),
    };
    let gesture = |number| GestureKey {
        api: key.api.clone(),
        repository: key.repository.clone(),
        number,
        gesture: number,
        made: Made::Forge,
    };
    let now = Timestamp::UNIX_EPOCH;
    let leased = Flight::leased(key.clone(), gesture(7), now);
    assert_eq!(key.to_string(), "https://api.github.com/o/r/main");
    assert_eq!(leased.until, now.checked_add(FLIGHT_LEASE).unwrap());
    assert!(leased.holds(&gesture(8), now));
    assert!(!leased.holds(&gesture(7), now));
    assert!(!leased.holds(&gesture(8), leased.until));
    let later = now.checked_add(FLIGHT_RENEWED).unwrap();
    let renewed = leased.clone().renewed(later);
    assert_eq!(
        (renewed.at, renewed.until),
        (now, later.checked_add(FLIGHT_LEASE).unwrap())
    );
    assert!(!renewed.released(later).holds(&gesture(8), later));
    assert_eq!(Some(FLIGHT_LEASE), FLIGHT_RENEWED.checked_mul(4));
}
