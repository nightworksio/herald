use std::sync::Mutex;

use herald_core::merging::{ChatMarks, RuleMarks, Runs};
use herald_ports::{Unkept, Written};
use herald_testing::{FakeStore, ScriptedHttp};

use super::*;
use crate::merging::tests::{base, entry, queue};

/// A forge reader refusing each read by its name, keeping how many pull
/// requests each read's chat gestures held.
#[derive(Debug, Default)]
struct Seen {
    chats: Mutex<Vec<usize>>,
}

impl Seen {
    fn refused<T: Send + 'static>(
        &self,
        what: &str,
        asked: Option<EnterAsked<'_>>,
    ) -> Boxed<'static, Result<T, Unpolled>> {
        if let Some(asked) = asked {
            self.chats
                .lock()
                .unwrap()
                .push(asked.chat.len() + asked.rules.len());
        }
        let refused = Unpolled::Unreadable(what.to_owned());
        Box::pin(async move { Err(refused) })
    }
}

impl MergeReader for Seen {
    fn branch<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: &'a str,
    ) -> Boxed<'a, Result<Branched, Unpolled>> {
        self.refused("branch", None)
    }

    fn entered<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: &'a str,
        asked: EnterAsked<'a>,
    ) -> Boxed<'a, Result<Vec<Entered>, Unpolled>> {
        self.refused("entered", Some(asked))
    }

    fn proved<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: &'a Entered,
        _: &'a Branched,
    ) -> Boxed<'a, Result<Proved, Unpolled>> {
        self.refused("proved", None)
    }

    fn candidates<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: &'a str,
        _: RuleAsked,
    ) -> Boxed<'a, Result<Vec<Candidate>, Unpolled>> {
        self.refused("candidates", None)
    }

    fn entry<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: (&'a str, u64),
        asked: EnterAsked<'a>,
    ) -> Boxed<'a, Result<Option<Entered>, Unpolled>> {
        self.refused("entry", Some(asked))
    }

    fn queued<'a>(&'a self, _: &'a dyn DynHttp, _: u64) -> Boxed<'a, Result<bool, Unpolled>> {
        self.refused("queued", None)
    }

    fn taken_back<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: &'a str,
        asked: EnterAsked<'a>,
    ) -> Boxed<'a, Result<Vec<TakenBack>, Unpolled>> {
        self.refused("taken_back", Some(asked))
    }

    fn took_back<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: (&'a str, u64),
        asked: EnterAsked<'a>,
    ) -> Boxed<'a, Result<Option<TakenBack>, Unpolled>> {
        self.refused("took_back", Some(asked))
    }

    fn merged<'a>(&'a self, _: &'a dyn DynHttp, _: u64) -> Boxed<'a, Result<bool, Unpolled>> {
        self.refused("merged", None)
    }

    fn forge_made<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: (&'a str, Option<&'a str>),
    ) -> Boxed<'a, Result<Option<Vec<String>>, Unpolled>> {
        self.refused("forge_made", None)
    }

    fn methods<'a>(&'a self, _: &'a dyn DynHttp) -> Boxed<'a, Result<Methods, Unpolled>> {
        self.refused("methods", None)
    }

    fn failed<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: (&'a str, &'a str),
    ) -> Boxed<'a, Result<Plan, Unpolled>> {
        self.refused("failed", None)
    }
}

fn refusal<T: fmt::Debug>(read: Result<T, Unpolled>) -> String {
    read.unwrap_err().into_reason()
}

fn mark() -> ChatMark {
    ChatMark {
        id: 1,
        into: true,
        by: "w".to_owned(),
        at: jiff::Timestamp::UNIX_EPOCH,
        head: None,
        destination: "team".to_owned(),
        user: "U1".to_owned(),
    }
}

#[test]
fn each_read_of_entries_takes_the_chat_gestures_kept_now_and_every_other_read_is_the_forge_s() {
    let chatted = MergeQueue {
        enter: vec![Enter::Chat(true)],
        ..queue(Runs::Forge)
    };
    let key = chat_key(&chatted);
    let store = FakeStore::default();
    let mut marks = ChatMarks::new(key.clone());
    marks.mark(1, mark());
    marks.mark(2, mark());
    assert!(matches!(
        pollster::block_on(store.put_chat_marks(&marks, None)),
        Ok(Written::Written(_))
    ));
    let seen = Seen::default();
    let chatting = Chatting {
        inner: &seen,
        store: Some(&store),
        key,
    };
    assert!(format!("{chatting:?}").starts_with("Chatting"));
    let http = ScriptedHttp::new(Vec::new());
    let asked = crate::merging::asked(&chatted);
    let entered = entry(1, ("w", "h1"), true);
    let branched = base();
    assert_eq!(
        [
            refusal(pollster::block_on(chatting.entered(&http, "main", asked))),
            refusal(pollster::block_on(chatting.entry(
                &http,
                ("main", 1),
                asked
            ))),
            refusal(pollster::block_on(
                chatting.taken_back(&http, "main", asked)
            )),
            refusal(pollster::block_on(chatting.took_back(
                &http,
                ("main", 1),
                asked
            ))),
            refusal(pollster::block_on(chatting.branch(&http, "main"))),
            refusal(pollster::block_on(
                chatting.proved(&http, &entered, &branched)
            )),
            refusal(pollster::block_on(chatting.queued(&http, 1))),
            refusal(pollster::block_on(chatting.merged(&http, 1))),
            refusal(pollster::block_on(chatting.forge_made(&http, ("h1", None)))),
            refusal(pollster::block_on(chatting.methods(&http))),
            refusal(pollster::block_on(chatting.failed(&http, ("h1", "ci")))),
            refusal(pollster::block_on(chatting.candidates(
                &http,
                "main",
                RuleAsked {
                    needs: herald_core::merging::Needs::default(),
                    least: herald_core::Permission::Write,
                    skew: herald_core::merging::SKEW,
                    number: None,
                }
            ))),
        ],
        [
            "entered",
            "entry",
            "taken_back",
            "took_back",
            "branch",
            "proved",
            "queued",
            "merged",
            "forge_made",
            "methods",
            "failed",
            "candidates"
        ]
    );
    assert_eq!(*seen.chats.lock().unwrap(), [2, 2, 2, 2]);
    assert!(kept(&chatted));
    assert!(!kept(&queue(Runs::Forge)));
}

#[test]
fn a_queue_entered_by_a_rule_reads_the_rule_entries_kept_now_and_no_chat_gestures() {
    let rule: herald_core::merging::Rule = serde_json::from_value(serde_json::json!({
        "name": "deps",
        "labels": { "any": ["dependencies"] }
    }))
    .unwrap();
    let ruled = MergeQueue {
        enter: vec![Enter::Rule(Box::new(rule))],
        ..queue(Runs::Forge)
    };
    let key = chat_key(&ruled);
    let store = FakeStore::default();
    let mut chats = ChatMarks::new(key.clone());
    chats.mark(1, mark());
    pollster::block_on(store.put_chat_marks(&chats, None)).unwrap();
    let mut rule_marks = RuleMarks::new(key.clone());
    rule_marks.mark(
        3,
        herald_core::merging::RuleMark {
            id: 1,
            rule: "deps".to_owned(),
            head: "h3".to_owned(),
            at: jiff::Timestamp::UNIX_EPOCH,
            into: true,
        },
    );
    pollster::block_on(store.put_rule_marks(&rule_marks, None)).unwrap();
    let seen = Seen::default();
    let chatting = Chatting {
        inner: &seen,
        store: Some(&store),
        key,
    };
    let http = ScriptedHttp::new(Vec::new());
    let asked = crate::merging::asked(&ruled);
    assert_eq!(
        [
            refusal(pollster::block_on(chatting.entered(&http, "main", asked))),
            refusal(pollster::block_on(chatting.entry(
                &http,
                ("main", 3),
                asked
            ))),
            refusal(pollster::block_on(
                chatting.taken_back(&http, "main", asked)
            )),
            refusal(pollster::block_on(chatting.took_back(
                &http,
                ("main", 3),
                asked
            ))),
        ],
        ["entered", "entry", "taken_back", "took_back"]
    );
    assert_eq!(*seen.chats.lock().unwrap(), [1, 1, 1, 1]);
    assert!(kept(&ruled));
    let failing = Chatting {
        inner: &seen,
        store: Some(&Unkept),
        key: chat_key(&ruled),
    };
    let unread = refusal(pollster::block_on(failing.entered(&http, "main", asked)));
    assert!(
        unread.starts_with("herald's record of the rule entries could not be read: "),
        "{unread}"
    );
}

#[test]
fn a_store_keeping_no_records_holds_no_chat_gesture_and_one_that_cannot_be_read_reads_nothing() {
    let chatted = MergeQueue {
        enter: vec![Enter::Chat(true)],
        ..queue(Runs::Forge)
    };
    let http = ScriptedHttp::new(Vec::new());
    let asked = crate::merging::asked(&chatted);
    let seen = Seen::default();
    let unkept = Chatting::<FakeStore> {
        inner: &seen,
        store: None,
        key: chat_key(&chatted),
    };
    assert_eq!(
        refusal(pollster::block_on(unkept.entered(&http, "main", asked))),
        "entered"
    );
    assert_eq!(*seen.chats.lock().unwrap(), [0]);
    let failing = Chatting {
        inner: &seen,
        store: Some(&Unkept),
        key: chat_key(&chatted),
    };
    let unread = refusal(pollster::block_on(failing.entered(&http, "main", asked)));
    assert!(
        unread.starts_with("herald's record of the chat gestures could not be read: "),
        "{unread}"
    );
    assert_eq!(seen.chats.lock().unwrap().len(), 1);
}
