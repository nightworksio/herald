//! A Teams press of a button that acts, answered for the presser alone with
//! a card holding its answer's button (ADR-0107).

use super::*;

#[test]
fn a_press_is_answered_for_the_presser_in_the_invoke_s_reply_and_leaves_no_work() {
    let teams = pair(1);
    let bot = Bot::new(publishing(&teams, &pair(2)));
    let signed = token(&header("k1"), &claims(at()), &teams);
    let offered = herald_core::Offered {
        verb: herald_core::Verb::Review,
        id: herald_core::OfferId::drawn([7; herald_core::OFFER_BYTES]),
        snoozes: None,
    };
    let mut pressed: Value = serde_json::from_slice(&activity("invoke", "5", SERVICE)).unwrap();
    pressed["name"] = json!("adaptiveCard/action");
    pressed["replyToId"] = json!(ACTIVITY_ID);
    pressed["value"] = json!({ "action": { "type": "Action.Execute", "verb": offered.button() }, "trigger": "manual" });
    let answered = bot.post(&signed, pressed.to_string().as_bytes());
    let (status, _, body) = said(&answered);
    assert_eq!(
        (status, &answered.job, &answered.refused),
        (200, &None, &None)
    );
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["type"], "application/vnd.microsoft.activity.message");
    assert!(
        body["value"]
            .as_str()
            .unwrap()
            .contains("herald keeps no offer for this button"),
        "{body}"
    );
    let mut unread = Bot::new(publishing(&teams, &pair(2)));
    unread.store = crate::harness::Failing {
        fault: crate::harness::Fault::ReadsActions,
        ..healthy()
    };
    let answered = unread.post(&signed, pressed.to_string().as_bytes());
    assert!(
        answered
            .refused
            .as_deref()
            .is_some_and(|why| why
                .starts_with("a press could not be answered: its offer could not be read: ")),
        "{:?}",
        answered.refused
    );
}

#[test]
fn a_press_confirmed_by_an_answer_is_answered_with_a_card_holding_its_confirm_for_the_presser() {
    let teams = pair(1);
    let bot = Bot::with(configured(true), publishing(&teams, &pair(2)));
    let signed = token(&header("k1"), &claims(at()), &teams);
    let id = herald_core::OfferId::drawn([8; herald_core::OFFER_BYTES]);
    let offer = herald_core::Offer {
        id: id.clone(),
        verb: herald_core::Verb::Rerun,
        destination: herald_core::DestinationName::new("teams"),
        workspace: TENANT.to_owned(),
        channel: "19:abc@thread.tacv2".to_owned(),
        message: ACTIVITY_ID.to_owned(),
        target: herald_core::Target {
            host: "github.com".to_owned(),
            repository: "o/open".to_owned(),
            number: 1,
            head: Some("h1".to_owned()),
            page: "https://github.com/o/open/pull/1/files".to_owned(),
            source: None,
            rule: None,
            job: Some(herald_core::PlannedJob {
                run: "42".to_owned(),
                job: "420".to_owned(),
            }),
        },
        expires: at().checked_add(SignedDuration::from_hours(1)).unwrap(),
        confirm: herald_core::Confirm::Answer,
        snoozes: None,
        signing: BTreeMap::new(),
        handing: BTreeMap::new(),
        pressed: None,
        route: None,
    };
    pollster::block_on(herald_ports::Actions::put_offer(
        &bot.store.inner,
        &offer,
        None,
    ))
    .unwrap();
    let button = |stage| herald_core::OfferButton {
        verb: herald_core::Verb::Rerun,
        id: id.clone(),
        stage,
    };
    let mut pressed: Value = serde_json::from_slice(&activity("invoke", "6", SERVICE)).unwrap();
    pressed["name"] = json!("adaptiveCard/action");
    pressed["replyToId"] = json!(ACTIVITY_ID);
    pressed["channelData"] = json!({ "tenant": { "id": TENANT } });
    pressed["value"] = json!({
        "action": { "type": "Action.Execute", "verb": button(herald_core::Stage::Pressed).id() },
        "trigger": "manual",
    });
    let answered = bot.post(&signed, pressed.to_string().as_bytes());
    let (status, _, body) = said(&answered);
    assert_eq!(
        (status, &answered.job, &answered.refused),
        (200, &None, &None)
    );
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["type"], "application/vnd.microsoft.card.adaptive");
    let card = &body["value"];
    assert_eq!(card["version"], "1.5");
    assert_eq!(
        card["body"][0]["text"],
        "o\\/open#1 at h1: herald will re-run its failed job 420 once."
    );
    assert_eq!(
        card["actions"],
        json!([{
            "type": "Action.Execute",
            "title": "Confirm",
            "verb": button(herald_core::Stage::Confirmed).id(),
        }])
    );
}
