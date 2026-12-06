//! What an erased store hands to the one it erases: the status page's link key, advised reports, re-runs, gestures, offers and Approve tokens.

use super::*;

#[test]
fn an_erased_store_hands_the_status_page_s_link_key_to_the_one_it_erases() {
    let store = Refusing { holding: true };
    let erased = Erased(&store as &dyn DynStore);
    let key = herald_core::LinkKey {
        key: "k".to_owned(),
    };
    assert_eq!(
        [
            answered(erased.link_key()),
            answered(erased.put_link_key(&key, None)),
        ],
        [Some(refused("link_key")), Some(refused("put_link_key"))]
    );
}

#[test]
fn an_erased_store_hands_the_names_of_advised_reports_to_the_one_it_erases() {
    let store = Refusing { holding: true };
    let erased = Erased(&store as &dyn DynStore);
    let named = herald_core::AdvisedReports::default();
    assert_eq!(
        [
            answered(erased.advised()),
            answered(erased.put_advised(&named, None)),
        ],
        [Some(refused("advised")), Some(refused("put_advised"))]
    );
}

#[test]
fn an_erased_store_hands_the_record_of_each_re_run_to_the_one_it_erases() {
    let store = Refusing { holding: true };
    let erased = Erased(&store as &dyn DynStore);
    let key = herald_core::RunKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
        run: "1".to_owned(),
        job: "10".to_owned(),
        head: "abc".to_owned(),
    };
    let action = herald_core::RerunRecord {
        key: key.clone(),
        operator: "octocat".to_owned(),
        credential: "HERALD_RERUN".to_owned(),
        at: Timestamp::UNIX_EPOCH,
        reruns: 0,
        outcome: herald_core::Reran::Calling,
    };
    assert_eq!(
        [
            answered(erased.action(&key)),
            answered(erased.put_action(&action, None)),
        ],
        [Some(refused("action")), Some(refused("put_action"))]
    );
}

/// An offer to review pull request 7 of `o/r`.
fn offer() -> herald_core::Offer {
    herald_core::Offer {
        id: herald_core::OfferId::drawn([1; herald_core::OFFER_BYTES]),
        verb: herald_core::Verb::Review,
        destination: herald_core::DestinationName::new("team"),
        workspace: "T1".to_owned(),
        channel: "C1".to_owned(),
        message: "1".to_owned(),
        target: herald_core::Target {
            host: "github.com".to_owned(),
            repository: "o/r".to_owned(),
            number: 7,
            head: None,
            page: "https://github.com/o/r/pull/7/files".to_owned(),
            source: None,
            rule: None,
            job: None,
        },
        expires: Timestamp::UNIX_EPOCH,
        confirm: herald_core::Confirm::SignIn,
        snoozes: None,
        signing: std::collections::BTreeMap::new(),
        handing: std::collections::BTreeMap::new(),
        pressed: None,
        route: None,
    }
}

#[test]
fn an_erased_store_hands_the_record_of_each_gesture_to_the_one_it_erases() {
    let store = Refusing { holding: true };
    let erased = Erased(&store as &dyn DynStore);
    let key = herald_core::merging::GestureKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
        number: 7,
        gesture: 70,
        made: herald_core::merging::Made::Forge,
    };
    let gesture = herald_core::merging::GestureRecord {
        key: key.clone(),
        by: "w".to_owned(),
        at: Timestamp::UNIX_EPOCH,
        queue: "main".to_owned(),
        seen: "abc".to_owned(),
        seen_at: Timestamp::UNIX_EPOCH,
        hand_off: None,
        taken_out: Vec::new(),
        own: herald_core::merging::Own::default(),
        entered_by: None,
    };
    let leaving = herald_core::merging::Leaving {
        left: herald_core::merging::Left::Unread,
        at: Timestamp::UNIX_EPOCH,
    };
    let left = herald_core::merging::LeftRecord::of(&gesture, leaving);
    let flight = herald_core::merging::Flight {
        key: herald_core::merging::FlightKey {
            api: key.api.clone(),
            repository: key.repository.clone(),
            branch: "main".to_owned(),
        },
        gesture: key.clone(),
        at: Timestamp::UNIX_EPOCH,
        until: Timestamp::UNIX_EPOCH,
    };
    let offer = offer();
    let snoozed = herald_core::Snoozed {
        key: herald_core::SnoozeKey {
            rule: "stale".to_owned(),
            host: "github.com".to_owned(),
            repository: "o/r".to_owned(),
            number: 7,
        },
        until: Timestamp::UNIX_EPOCH,
        by: "octocat".to_owned(),
    };
    let chats = herald_core::merging::ChatMarks::new(herald_core::merging::ChatKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
    });
    let rules = herald_core::merging::RuleMarks::new(chats.key.clone());
    assert_eq!(
        [
            answered(erased.gesture(&key)),
            answered(erased.put_gesture(&gesture, None)),
            answered(erased.left_record(&left.key)),
            answered(erased.put_left_record(&left, None)),
            answered(erased.flight(&flight.key)),
            answered(erased.put_flight(&flight, None)),
            answered(erased.offer(&offer.id)),
            answered(erased.put_offer(&offer, None)),
            answered(erased.snoozed(&snoozed.key)),
            answered(erased.put_snoozed(&snoozed, None)),
            answered(erased.chat_marks(&chats.key)),
            answered(erased.put_chat_marks(&chats, None)),
            answered(erased.rule_marks(&rules.key)),
            answered(erased.put_rule_marks(&rules, None)),
        ],
        [
            "gesture",
            "put_gesture",
            "left_record",
            "put_left_record",
            "flight",
            "put_flight",
            "offer",
            "put_offer",
            "snoozed",
            "put_snoozed",
            "chat_marks",
            "put_chat_marks",
            "rule_marks",
            "put_rule_marks"
        ]
        .map(|what| Some(refused(what)))
    );
}

#[test]
fn an_erased_store_hands_each_person_s_approve_token_to_the_one_it_erases() {
    let store = Refusing { holding: true };
    let erased = Erased(&store as &dyn DynStore);
    let token = herald_core::ApproveToken::new(
        herald_core::ApproveTokenKey {
            source: "lab".to_owned(),
            person: "ada".to_owned(),
        },
        b"sealed",
        Timestamp::UNIX_EPOCH,
        (None, None),
    );
    assert_eq!(
        [
            answered(erased.approve_token(&token.key)),
            answered(erased.put_approve_token(&token, None)),
            answered(erased.forget_approve_token(&token.key)),
        ],
        ["approve_token", "put_approve_token", "forget_approve_token"]
            .map(|what| Some(refused(what)))
    );
}
