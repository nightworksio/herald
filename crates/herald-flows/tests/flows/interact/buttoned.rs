//! An answer to a press carrying a button: sent with it, to the presser
//! alone (ADR-0098).

use super::*;

#[test]
fn an_answer_carrying_a_button_is_sent_with_it() {
    let answer = Answer {
        said: "**hi**".to_owned(),
        public: false,
        trouble: None,
        button: None,
    };
    let destination = DestinationName::new("discord");
    let buttoned = Answer {
        button: Some(herald_core::AnswerButton {
            id: "herald:rerun:x:done".to_owned(),
            label: "Done".to_owned(),
        }),
        ..answer.clone()
    };
    let pressed = World::new(
        "",
        Script::answering(&[(
            &format!("/webhooks/{APPLICATION}/{TOKEN}/messages/@original"),
            200,
            "{}",
        )]),
    );
    assert_eq!(
        pollster::block_on(replied(
            &pressed.connected,
            &destination,
            &discord_replying(),
            &buttoned,
            at(),
        )),
        Ok(())
    );
    let body: serde_json::Value = serde_json::from_slice(&pressed.script.bodies()[0]).unwrap();
    assert_eq!(
        body["components"][0]["components"][0]["custom_id"],
        "herald:rerun:x:done"
    );
}
