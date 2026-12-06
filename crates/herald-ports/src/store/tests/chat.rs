//! The chat gestures and rule entries a store keeps, through its keeper.

use super::*;

#[test]
fn the_chat_gestures_and_rule_entries_kept_somewhere_read_and_write_as_their_keeper_does() {
    let chats = herald_core::merging::ChatMarks::new(herald_core::merging::ChatKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
    });
    let record = GestureRecord {
        key: GestureKey {
            api: "https://api.github.com".to_owned(),
            repository: "o/r".to_owned(),
            number: 7,
            gesture: 70,
            made: herald_core::merging::Made::Chat,
        },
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
    let keeper = OneGesture(record);
    let kept = Some(&keeper);
    assert_eq!(pollster::block_on(kept.chat_marks(&chats.key)), Ok(None));
    assert_eq!(
        pollster::block_on(kept.put_chat_marks(&chats, Some(Version(1)))),
        Ok(Written::Written(Version(7)))
    );
    let rules = herald_core::merging::RuleMarks::new(chats.key.clone());
    assert_eq!(pollster::block_on(kept.rule_marks(&rules.key)), Ok(None));
    assert_eq!(
        pollster::block_on(kept.put_rule_marks(&rules, Some(Version(1)))),
        Ok(Written::Written(Version(9)))
    );
    for unkept in [None, Some(&Unkept)] {
        assert_eq!(
            unsupported(unkept.chat_marks(&chats.key)),
            naming("re-runs")
        );
        assert_eq!(
            unsupported(unkept.put_chat_marks(&chats, None)),
            naming("re-runs")
        );
        assert_eq!(
            unsupported(unkept.rule_marks(&rules.key)),
            naming("re-runs")
        );
        assert_eq!(
            unsupported(unkept.put_rule_marks(&rules, None)),
            naming("re-runs")
        );
    }
}
