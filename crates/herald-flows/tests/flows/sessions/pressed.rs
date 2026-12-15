//! Presses of a button that acts, heard over a session: each is deferred
//! for the presser where its destination waits for that, then answered, or
//! said where it could not be deferred or taken up.

use super::*;

fn offered() -> herald_core::Offered {
    herald_core::Offered {
        verb: herald_core::Verb::Review,
        id: herald_core::OfferId::drawn([6; herald_core::OFFER_BYTES]),
        snoozes: None,
    }
}

fn pressed_in_guild() -> Received {
    text(&json!({ "op": 0, "s": 2, "t": "INTERACTION_CREATE", "d": {
        "id": "900",
        "token": "tok",
        "type": 3,
        "application_id": APPLICATION,
        "channel_id": CHANNEL,
        "guild_id": GUILD,
        "member": { "user": { "id": "423456789012345678" }, "roles": [] },
        "message": { "id": "723456789012345678" },
        "data": { "custom_id": offered().button() },
    }}))
}

fn pressed_envelope() -> Received {
    Received::Text(
        json!({ "envelope_id": "e3", "type": "interactive", "payload": {
            "type": "block_actions",
            "team": { "id": "T0123456789" },
            "user": { "id": "U0123456789" },
            "channel": { "id": "C0123456789" },
            "container": { "type": "message", "message_ts": "1793448000.000100" },
            "response_url": "https://hooks.slack.com/actions/T1/2/abc",
            "actions": [{ "action_id": offered().button() }],
        }})
        .to_string(),
    )
}

const UNOFFERED: &str = "herald keeps no offer for this button";

#[tokio::test(start_paused = true)]
async fn the_gateway_defers_a_press_for_the_presser_alone_then_answers_it() {
    let sockets =
        ScriptedSockets::opening(vec![Ok(vec![hello(60_000), ready(), pressed_in_guild()])]);
    let answers = Answers::of(vec![
        answer(&format!("/interactions/900/{TOKEN}/callback"), 204, ""),
        answer(
            &format!("/webhooks/{APPLICATION}/{TOKEN}/messages/@original"),
            200,
            "{}",
        ),
    ]);
    let world = World::new("discord", answers, sockets).await;
    let heard = world.served(4, |line| line.starts_with("Pressed(")).await;
    assert!(
        heard
            .iter()
            .any(|line| line.starts_with("Pressed(") && line.contains("sent: Ok(())")),
        "{heard:?}"
    );
    let seen = world.answers.seen();
    assert!(seen[0].ends_with("/callback"), "{seen:?}");
    assert!(seen[1].ends_with("/messages/@original"), "{seen:?}");
    let bodies = world.answers.bodies();
    assert_eq!(
        serde_json::from_str::<Value>(&bodies[0]).unwrap()["data"]["flags"],
        64,
        "the deferral is seen by the presser alone: {bodies:?}"
    );
    assert!(bodies[1].contains(UNOFFERED), "{bodies:?}");
}

#[tokio::test(start_paused = true)]
async fn a_press_the_gateway_cannot_defer_is_said_and_not_worked() {
    let sockets = ScriptedSockets::opening(vec![Ok(vec![hello(60_000), pressed_in_guild()])]);
    let world = World::new("discord", Answers::default(), sockets).await;
    let heard = world
        .served(4, |line| line.contains("could not be deferred"))
        .await;
    assert!(
        heard.iter().any(|line| line
            .starts_with("discord: a press was not answered: it could not be deferred: ")),
        "{heard:?}"
    );
    assert_eq!(world.answers.seen().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_press_with_no_place_is_answered_as_unavailable_and_said() {
    let opened = || {
        answer(
            "/apps.connections.open",
            200,
            r#"{"ok": true, "url": "wss://wss-primary.slack.com/link"}"#,
        )
    };
    let told = Answers::of(vec![
        opened(),
        answer("[REDACTED:the press's response URL]", 200, "ok"),
    ]);
    let world = World::new(
        "slack",
        told,
        ScriptedSockets::opening(vec![Ok(vec![pressed_envelope()])]),
    )
    .await;
    let heard = world
        .served(0, |line| line.contains("was not answered"))
        .await;
    assert_eq!(
        heard,
        ["slack: a press was not answered: no more is answered at once"]
    );
    let bodies = world.answers.bodies();
    assert!(
        bodies[1].contains("herald could not answer just now"),
        "{bodies:?}"
    );

    let untold = World::new(
        "slack",
        Answers::of(vec![opened()]),
        ScriptedSockets::opening(vec![Ok(vec![pressed_envelope()])]),
    )
    .await;
    let heard = untold
        .served(0, |line| line.contains("was not answered"))
        .await;
    assert!(
        heard[0].starts_with("slack: a press was not answered: no more is answered at once, and the presser could not be told: "),
        "{heard:?}"
    );
}
