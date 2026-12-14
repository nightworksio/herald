use herald_core::merging::{CheckState, RoleLost};
use herald_kinds::Proved;
use herald_ports::{Algorithm, CryptoError};
use herald_testing::{FakeSigner, FakeStore, ScriptedHttp};
use lunarlight_secret::Secret;
use serde_json::json;

use super::*;
use crate::merging::tests::stores::Judging;
use crate::merging::tests::{Fixed, entry, green as proved, now, queue};

/// The rule `deps`: a pull request labelled `dependencies` whose checks
/// are green, forks too.
fn deps() -> Enter {
    let rule: Rule = serde_json::from_value(json!({
        "name": "deps",
        "labels": { "any": ["dependencies"] },
        "checks": "green",
        "forks": true
    }))
    .unwrap();
    Enter::Rule(Box::new(rule))
}

/// A queue `runs` runs, entered by `deps` beside the label.
fn ruled(runs: Runs) -> MergeQueue {
    MergeQueue {
        enter: vec![Enter::default(), deps()],
        rule_lost: RoleLost::TakeOut,
        ..queue(runs)
    }
}

/// Pull request `number` on `head`, labelled `labels`, its checks
/// proved as `checks`.
fn candidate(number: u64, head: &str, labels: &[&str], checks: Option<Proved>) -> Candidate {
    Candidate {
        number,
        head: head.to_owned(),
        draft: false,
        facts: Facts {
            author: Some("renovate[bot]".to_owned()),
            bot: Some(true),
            fork: Some(false),
            labels: labels.iter().map(|label| (*label).to_owned()).collect(),
            ..Facts::default()
        },
        proved: checks,
    }
}

/// A labelled pull request `number` on `head` whose checks passed.
fn passing(number: u64, head: &str) -> Candidate {
    candidate(
        number,
        head,
        &["dependencies"],
        Some(proved(CheckState::Passed, true)),
    )
}

/// What `reader` judges of `queue` with `entries` and `marks`.
fn judging(
    reader: &Fixed,
    queue: &MergeQueue,
    (entries, marks): (&[Entered], Option<&RuleMarks>),
) -> Result<Vec<(Ruled, String)>, Unpolled> {
    let http = ScriptedHttp::new(Vec::new());
    pollster::block_on(judged((reader, &http), queue, (entries, marks), now()))
}

/// A mark of `deps` on `number`'s `head`, unrecorded.
fn entering(number: u64, head: &str) -> (Ruled, String) {
    (unmarked(number, "deps", true), head.to_owned())
}

#[test]
fn a_queue_no_rule_enters_reads_no_pull_request_for_one() {
    let reader = Fixed::default();
    assert_eq!(
        judging(&reader, &queue(Runs::Herald), (&[], None)),
        Ok(Vec::new())
    );
    assert_eq!(reader.ruled.lock().unwrap().len(), 0);
    let http = ScriptedHttp::new(Vec::new());
    let unruled = queue(Runs::Herald);
    let stood = pollster::block_on(stands((&reader, &http), &unruled, ("deps", 7), now()));
    assert_eq!(stood, Ok(false));
}

#[test]
fn each_open_head_a_rule_holds_for_enters_and_drafts_entries_marked_heads_and_others_do_not() {
    let mut draft = passing(2, "h2");
    draft.draft = true;
    let mut marks = RuleMarks::new(chat_key(&ruled(Runs::Herald)));
    marks.mark(
        4,
        RuleMark {
            id: 1,
            rule: "other".to_owned(),
            head: "h4".to_owned(),
            at: now(),
            into: false,
        },
    );
    let reader = Fixed {
        candidates: Some(vec![
            passing(1, "h1"),
            draft,
            passing(3, "h3"),
            passing(4, "h4"),
            candidate(5, "h5", &["docs"], None),
            passing(6, "h6"),
            passing(7, "h7"),
            passing(8, "h8"),
        ]),
        whole: Some(vec![
            passing(1, "h1"),
            candidate(
                6,
                "h6",
                &["dependencies"],
                Some(proved(CheckState::Failed, true)),
            ),
            candidate(
                7,
                "h7",
                &["dependencies"],
                Some(proved(CheckState::Passed, false)),
            ),
            passing(8, "h9"),
        ]),
        ..Fixed::default()
    };
    let entries = [entry(3, ("h3", "h3"), true)];
    assert_eq!(
        judging(&reader, &ruled(Runs::Herald), (&entries, Some(&marks))),
        Ok(vec![entering(1, "h1")])
    );
    let asked: Vec<(Option<u64>, bool)> = reader
        .ruled
        .lock()
        .unwrap()
        .iter()
        .map(|asked| (asked.number, asked.needs.checks))
        .collect();
    assert_eq!(
        asked,
        [
            (None, false),
            (Some(1), true),
            (Some(6), true),
            (Some(7), true),
            (Some(8), true)
        ]
    );
}

#[test]
fn a_rule_asking_nothing_costly_is_judged_on_the_listing_alone() {
    let rule: Rule = serde_json::from_value(json!({
        "name": "deps",
        "labels": { "any": ["dependencies"] }
    }))
    .unwrap();
    let cheap = MergeQueue {
        enter: vec![Enter::Rule(Box::new(rule))],
        ..queue(Runs::Herald)
    };
    let reader = Fixed {
        candidates: Some(vec![candidate(1, "h1", &["dependencies"], None)]),
        ..Fixed::default()
    };
    assert_eq!(
        judging(&reader, &cheap, (&[], None)),
        Ok(vec![entering(1, "h1")])
    );
    assert_eq!(reader.ruled.lock().unwrap().len(), 1);
}

#[test]
fn on_a_queue_the_forge_runs_an_entry_whose_rule_no_longer_stands_is_taken_out() {
    let by = |entered_by: EnteredBy, number: u64| {
        let mut entered = entry(number, ("h1", "h1"), true);
        entered.gesture.entered_by = entered_by;
        entered
    };
    let entries = [
        by(EnteredBy::Rule("deps".to_owned()), 1),
        by(EnteredBy::Rule("deps".to_owned()), 2),
        by(EnteredBy::Rule("renamed".to_owned()), 3),
        by(EnteredBy::Label, 4),
    ];
    let reader = Fixed {
        candidates: Some(vec![
            candidate(1, "h1", &["dependencies"], None),
            candidate(2, "h1", &["docs"], None),
        ]),
        ..Fixed::default()
    };
    let out = |number: u64, rule: &str| (unmarked(number, rule, false), "h1".to_owned());
    assert_eq!(
        judging(&reader, &ruled(Runs::Forge), (&entries, None)),
        Ok(vec![out(2, "deps"), out(3, "renamed")])
    );
    let stood: Vec<(Option<u64>, bool, bool)> = reader
        .ruled
        .lock()
        .unwrap()
        .iter()
        .map(|asked| (asked.number, asked.needs.checks, asked.needs.arrived))
        .collect();
    assert_eq!(
        stood,
        [
            (None, false, false),
            (Some(1), false, false),
            (Some(2), false, false)
        ]
    );
    let unread = Fixed::default();
    assert!(judging(&unread, &ruled(Runs::Forge), (&entries, None)).is_err());
}

#[test]
fn more_open_pull_requests_than_a_read_takes_in_whole_are_refused() {
    let many: Vec<Candidate> = (1..=u64::try_from(MOST_ENTERED).unwrap() + 1)
        .map(|number| passing(number, &format!("h{number}")))
        .collect();
    let reader = Fixed {
        candidates: Some(many),
        ..Fixed::default()
    };
    let refused = judging(&reader, &ruled(Runs::Herald), (&[], None)).unwrap_err();
    let why = refused.into_reason();
    assert!(
        why.starts_with(&format!("more than {MOST_ENTERED} open pull requests")),
        "{why}"
    );
}

#[test]
fn as_many_open_pull_requests_as_a_read_takes_in_whole_are_judged() {
    let most: Vec<Candidate> = (1..=u64::try_from(MOST_ENTERED).unwrap())
        .map(|number| passing(number, &format!("h{number}")))
        .collect();
    let reader = Fixed {
        candidates: Some(most),
        ..Fixed::default()
    };
    let judged = judging(&reader, &ruled(Runs::Herald), (&[], None)).unwrap();
    assert_eq!(judged.len(), MOST_ENTERED);
}

#[test]
fn whether_a_rule_still_stands_is_read_without_its_head_s_checks_or_age() {
    let rule: Rule = serde_json::from_value(json!({
        "name": "aged",
        "labels": { "any": ["dependencies"] },
        "checks": "green",
        "after": "1h"
    }))
    .unwrap();
    let aged = MergeQueue {
        enter: vec![Enter::Rule(Box::new(rule))],
        ..queue(Runs::Forge)
    };
    let reader = Fixed {
        candidates: Some(vec![candidate(1, "h1", &["dependencies"], None)]),
        ..Fixed::default()
    };
    let http = ScriptedHttp::new(Vec::new());
    assert_eq!(
        pollster::block_on(stands((&reader, &http), &aged, ("aged", 1), now())),
        Ok(true)
    );
    let asked: Vec<(Option<u64>, Needs)> = reader
        .ruled
        .lock()
        .unwrap()
        .iter()
        .map(|asked| (asked.number, asked.needs))
        .collect();
    assert_eq!(asked, [(Some(1), Needs::default())]);
}

/// A host that signs as the fake one does, and draws random bytes as it
/// does where it draws any.
struct Drawing(bool);

impl Signer for Drawing {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: &Secret<String>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        FakeSigner.sign(algorithm, key, message).await
    }

    async fn public(
        &self,
        algorithm: Algorithm,
        key: &Secret<String>,
    ) -> Result<Vec<u8>, CryptoError> {
        FakeSigner.public(algorithm, key).await
    }

    async fn random(&self, length: usize) -> Option<Vec<u8>> {
        if self.0 {
            FakeSigner.random(length).await
        } else {
            None
        }
    }
}

#[test]
fn the_marks_a_run_makes_are_written_at_once_and_a_head_a_rule_marked_is_never_marked_twice() {
    let queue = ruled(Runs::Herald);
    let store = FakeStore::default();
    let record = |store: &FakeStore, ruled: Vec<(Ruled, String)>| {
        pollster::block_on(recorded((store, &Drawing(true)), &queue, ruled, now()))
    };
    assert_eq!(record(&store, Vec::new()), Vec::new());
    let out = (unmarked(2, "deps", false), "h2".to_owned());
    let made = record(&store, vec![entering(1, "h1"), out]);
    assert!(
        made.iter().all(|ruled| ruled.recorded == Some(Ok(()))),
        "{made:?}"
    );
    let again = record(&store, vec![entering(1, "h1")]);
    assert_eq!(again[0].recorded, Some(Ok(())));
    let stored = pollster::block_on(kept(&store, &queue)).unwrap().unwrap();
    assert_eq!(stored.pulls[&1].len(), 1);
    assert!(!stored.pulls[&2][0].into);
}

#[test]
fn marks_that_cannot_be_drawn_read_or_written_say_why_and_none_is_kept() {
    let queue = ruled(Runs::Herald);
    let said = |store: &dyn Fn(Vec<(Ruled, String)>) -> Vec<Ruled>| {
        store(vec![entering(1, "h1")])
            .into_iter()
            .map(|ruled| ruled.recorded.unwrap().unwrap_err())
            .collect::<Vec<_>>()
    };
    let fake = FakeStore::default();
    let drawless =
        said(&|ruled| pollster::block_on(recorded((&fake, &Drawing(false)), &queue, ruled, now())));
    assert_eq!(drawless, [UNDRAWN]);
    let raced = said(&|ruled| {
        pollster::block_on(recorded(
            (&Judging::Conflicting, &FakeSigner),
            &queue,
            ruled,
            now(),
        ))
    });
    assert_eq!(raced, [RULES_RACED]);
    let down = said(&|ruled| {
        pollster::block_on(recorded(
            (&Judging::Down, &FakeSigner),
            &queue,
            ruled,
            now(),
        ))
    });
    assert!(
        down[0].starts_with("herald's record of the rule entries could not be read: "),
        "{down:?}"
    );
    assert!(pollster::block_on(kept(&Judging::Down, &queue)).is_err());
    assert_eq!(pollster::block_on(kept(&fake, &queue)), Ok(None));
}

#[test]
fn a_queue_s_rules_are_judged_with_its_entries_and_said_unless_its_entries_are_withheld() {
    let deps = ruled(Runs::Herald);
    let reader = Fixed {
        candidates: Some(vec![passing(1, "h1")]),
        ..Fixed::default()
    };
    let http = ScriptedHttp::new(Vec::new());
    let due = |withheld: Option<usize>| super::super::Due {
        judged: Vec::new(),
        branched: crate::merging::tests::base(),
        idle: Vec::new(),
        cancels: Ok(Vec::new()),
        withheld,
    };
    let unkept = (None::<&FakeStore>, &FakeSigner, true);
    let (kept_due, said) = pollster::block_on(queue_ruled(
        (&reader, &http),
        &deps,
        unkept,
        due(None),
        now(),
    ))
    .unwrap();
    assert!(kept_due.is_some());
    assert_eq!(said, [unmarked(1, "deps", true)]);
    let (_, withheld) = pollster::block_on(queue_ruled(
        (&reader, &http),
        &deps,
        unkept,
        due(Some(1)),
        now(),
    ))
    .unwrap();
    assert_eq!(withheld, Vec::new());
    let store = FakeStore::default();
    let (rereads, recorded) = pollster::block_on(queue_ruled(
        (&reader, &http),
        &deps,
        (Some(&store), &FakeSigner, true),
        due(None),
        now(),
    ))
    .unwrap();
    assert!(rereads.is_none());
    assert_eq!(recorded[0].recorded, Some(Ok(())));
    let unruled = queue(Runs::Herald);
    let (unread, none) = pollster::block_on(queue_ruled(
        (&Fixed::default(), &http),
        &unruled,
        unkept,
        due(None),
        now(),
    ))
    .unwrap();
    assert!(unread.is_some());
    assert_eq!(none, Vec::new());
    let down = pollster::block_on(queue_ruled(
        (&reader, &http),
        &deps,
        (Some(&Judging::Down), &FakeSigner, false),
        due(None),
        now(),
    ));
    assert!(down.is_err());
}
