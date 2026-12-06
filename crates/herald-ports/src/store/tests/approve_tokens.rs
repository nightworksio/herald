//! The Approve tokens a store keeps, through its keeper (ADR-0110).

use super::*;

#[test]
fn an_approve_token_kept_somewhere_reads_writes_and_is_forgotten_as_its_keeper_does() {
    let key = herald_core::ApproveTokenKey {
        source: "lab".to_owned(),
        person: "ada".to_owned(),
    };
    let token =
        herald_core::ApproveToken::new(key.clone(), b"sealed", Timestamp::UNIX_EPOCH, (None, None));
    let record = GestureRecord {
        key: GestureKey {
            api: "https://gitlab.com/api/v4".to_owned(),
            repository: "g/open".to_owned(),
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
    assert_eq!(pollster::block_on(kept.approve_token(&key)), Ok(None));
    assert_eq!(
        pollster::block_on(kept.put_approve_token(&token, Some(Version(1)))),
        Ok(Written::Written(Version(8)))
    );
    assert_eq!(pollster::block_on(kept.forget_approve_token(&key)), Ok(()));
    for unkept in [None, Some(&Unkept)] {
        assert_eq!(unsupported(unkept.approve_token(&key)), naming("re-runs"));
        assert_eq!(
            unsupported(unkept.put_approve_token(&token, None)),
            naming("re-runs")
        );
        assert_eq!(
            unsupported(unkept.forget_approve_token(&key)),
            naming("re-runs")
        );
    }
}
