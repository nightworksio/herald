//! A queue whose gesture is a chat gesture takes the ones herald keeps for
//! its repository as the forge's own: handed over once, recorded under a
//! key of herald's own, and no entry once a later one takes it back, with no
//! label event or comment read (ADR-0098 decision 6).

use herald_core::merging::{CancelKey, ChatKey, ChatMark, ChatMarks, Made, TakeOut, TakenOut};
use herald_flows::{TookOut, Undo};

use super::taken::{dequeued, dequeues, in_queue, read_with};
use super::*;

pub(super) const CHAT: &str = "enter = { chat = true }\n";

pub(super) fn chat_mark(id: u64, into: bool) -> ChatMark {
    ChatMark {
        id,
        into,
        by: "w".to_owned(),
        at: gestured_at(),
        head: Some("h7".to_owned()),
        destination: "team".to_owned(),
        user: "U1".to_owned(),
    }
}

pub(super) fn kept_with(store: &Failing, marks: &[ChatMark]) {
    let key = ChatKey {
        api: GITHUB_API.to_owned(),
        repository: "o/r".to_owned(),
    };
    let kept = pollster::block_on(store.inner.chat_marks(&key))
        .unwrap()
        .map(|kept| kept.version);
    let mut chats = ChatMarks::new(key);
    for mark in marks {
        chats.mark(7, mark.clone());
    }
    pollster::block_on(store.inner.put_chat_marks(&chats, kept)).unwrap();
}

pub(super) fn chatted() -> GestureKey {
    GestureKey {
        gesture: 900,
        made: Made::Chat,
        ..key()
    }
}

/// What the chat queue does with each pull request whose gesture was taken
/// back, applied where `apply`.
fn undone(store: &Failing, forge: &Forge, apply: bool) -> Vec<Undo> {
    match read_with(store, forge, (CHAT, apply, Budget::UNBOUNDED)) {
        Cancels::Read(cancels) => cancels.into_iter().map(|cancel| cancel.next).collect(),
        unread @ Cancels::Unread(_) => panic!("{unread:?}"),
    }
}

#[test]
fn a_chat_gesture_is_handed_over_once_under_herald_s_own_key_and_is_no_entry_once_taken_back() {
    let store = healthy();
    kept_with(&store, &[chat_mark(900, true)]);
    let forge = scripted();
    assert_eq!(
        run(CHAT, (&store, &forge, &the_secrets()), true),
        [Next::Took(Took::Queued)]
    );
    assert!(
        !forge.lines().contains(&EVENTS.to_owned()),
        "{:?}",
        forge.lines()
    );
    let kept = pollster::block_on(store.inner.gesture(&chatted())).unwrap();
    assert_eq!(kept.unwrap().value.by, "w");
    assert_eq!(record(&store), None);
    kept_with(&store, &[chat_mark(900, true), chat_mark(901, false)]);
    assert_eq!(
        run(CHAT, (&store, &scripted(), &the_secrets()), false),
        Vec::<Next>::new()
    );
}

#[test]
fn a_chat_dequeue_after_the_hand_off_takes_the_pull_request_out_of_the_forge_s_queue_once() {
    let store = healthy();
    kept_with(&store, &[chat_mark(900, true)]);
    assert_eq!(
        run(CHAT, (&store, &scripted(), &the_secrets()), true),
        [Next::Took(Took::Queued)]
    );
    kept_with(&store, &[chat_mark(900, true), chat_mark(901, false)]);
    let forge = scripted()
        .answering(IN_QUEUE, &[in_queue(1)])
        .answering(GRAPHQL, &[dequeued()]);
    assert_eq!(undone(&store, &forge, false), [Undo::TakeOut]);
    assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
    assert_eq!(undone(&store, &forge, true), [Undo::Took(TookOut::Out)]);
    assert_eq!(forge.carrying("write-value"), [GRAPHQL]);
    assert_eq!(dequeues(&forge), 1);
    assert!(
        !forge.lines().contains(&EVENTS.to_owned()),
        "{:?}",
        forge.lines()
    );
    let record = pollster::block_on(store.inner.gesture(&chatted()))
        .unwrap()
        .unwrap()
        .value;
    assert_eq!(
        record.taken_out,
        [TakeOut {
            cancel: Some(CancelKey {
                id: 901,
                by: "w".to_owned(),
                at: gestured_at(),
            }),
            credential: "HERALD_MERGE".to_owned(),
            at: NOON,
            outcome: TakenOut::Out,
        }]
    );
    let again = scripted().answering(IN_QUEUE, &[in_queue(1)]);
    assert_eq!(
        undone(&store, &again, true),
        [Undo::Recorded {
            outcome: TakenOut::Out,
            at: NOON
        }]
    );
    assert_eq!(again.carrying("write-value"), Vec::<String>::new());
}
