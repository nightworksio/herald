//! A rule enters a pull request into herald's own queue: the run that
//! takes the queue's steps marks each head the rule holds for once, a dry
//! run says it would, and a rule that no longer stands on the head right
//! before a step takes the pull request out as removed (ADR-0124).

use herald_core::merging::{ChatKey, Left, LeftKey, RuleMark, RuleMarks, StepKind, Stepped};
use herald_flows::{Acted, Budget, Found, Next, RULES_RACED, Ruled};
use herald_ports::Actions as _;
use jiff::SignedDuration;

use super::{GITHUB_API, MERGE, OWN, answer, applied, github};
use crate::harness::{Failing, Fault, NOON, healthy};
use crate::merging::handed::{BASE, HEAD};

/// The rule `deps` entering whatever holds `label`, forks too.
fn ruled(label: &str) -> String {
    format!(
        "enter = [{{ rule = {{ name = \"deps\", labels = {{ any = [\"{label}\"] }}, forks = true }} }}]\n"
    )
}

/// The repository's rule entries.
fn chat_key() -> ChatKey {
    ChatKey {
        api: GITHUB_API.to_owned(),
        repository: "o/r".to_owned(),
    }
}

/// The rule entries `store` keeps.
fn marks(store: &Failing) -> Vec<(u64, String, String, bool)> {
    pollster::block_on(store.inner.rule_marks(&chat_key()))
        .unwrap()
        .map(|kept| kept.value.pulls)
        .unwrap_or_default()
        .into_iter()
        .flat_map(|(number, marks)| {
            marks
                .into_iter()
                .map(move |mark| (number, mark.rule, mark.head, mark.into))
        })
        .collect()
}

/// The read of herald's own queue entered by `enter`, applied where
/// `apply`.
fn read(
    enter: &str,
    (store, forge): (&Failing, &super::Forge),
    apply: bool,
) -> herald_flows::MergeQueueRead {
    super::super::run_read(
        &format!("{OWN}{enter}"),
        (store, forge, &super::super::the_secrets()),
        (apply, Budget::UNBOUNDED),
    )
}

/// Pull request 7's mark by the rule `deps` as `recorded` says.
fn deps(recorded: Option<Result<(), String>>) -> Ruled {
    Ruled {
        number: 7,
        rule: "deps".to_owned(),
        into: true,
        recorded,
    }
}

#[test]
fn a_rule_enters_the_head_it_holds_for_once_and_the_queue_merges_it() {
    let store = healthy();
    let forge = github(HEAD, &[], 0);
    let first = read(&ruled("herald:merge"), (&store, &forge), true);
    assert_eq!(first.ruled, [deps(Some(Ok(())))]);
    let Found::Entries(entries) = &first.found else {
        panic!("{first:?}");
    };
    assert_eq!(
        entries
            .iter()
            .map(|judged| judged.next.clone())
            .collect::<Vec<_>>(),
        [Next::Acted(Acted::Stepped(StepKind::Merge, Stepped::Took))]
    );
    assert_eq!(
        entries[0].entered.gesture.entered_by,
        herald_core::merging::EnteredBy::Rule("deps".to_owned())
    );
    assert_eq!(
        marks(&store),
        [(7, "deps".to_owned(), HEAD.to_owned(), true)]
    );
    let again = read(
        &ruled("herald:merge"),
        (&store, &github(HEAD, &[], 0)),
        true,
    );
    assert_eq!(again.ruled, Vec::new(), "{again:?}");
    assert_eq!(marks(&store).len(), 1);
}

#[test]
fn a_dry_run_says_what_a_rule_would_enter_and_marks_nothing() {
    let store = healthy();
    let forge = github(HEAD, &[], 0);
    let dry = read(&ruled("herald:merge"), (&store, &forge), false);
    assert_eq!(dry.ruled, [deps(None)]);
    assert_eq!(dry.found, Found::Entries(Vec::new()));
    assert_eq!(marks(&store), Vec::new());
    let other = read(&ruled("dependencies"), (&store, &forge), false);
    assert_eq!(other.ruled, Vec::new(), "{other:?}");
}

#[test]
fn a_rule_entry_that_cannot_be_recorded_says_why_and_enters_nothing() {
    for (fault, said) in [
        (
            Fault::WritesRules,
            "herald's record of the rule entries could not be written: ",
        ),
        (Fault::RulesConflict, RULES_RACED),
    ] {
        let store = Failing { fault, ..healthy() };
        let forge = github(HEAD, &[], 0);
        let refused = read(&ruled("herald:merge"), (&store, &forge), true);
        let [
            Ruled {
                recorded: Some(Err(why)),
                ..
            },
        ] = &refused.ruled[..]
        else {
            panic!("{refused:?}");
        };
        assert!(why.starts_with(said), "{why}");
        assert_eq!(refused.found, Found::Entries(Vec::new()));
    }
    for fault in [Fault::ReadsRules, Fault::ReadsRulesOnce] {
        let unread = Failing { fault, ..healthy() };
        let forge = github(HEAD, &[], 0);
        let unreadable = read(&ruled("herald:merge"), (&unread, &forge), true);
        let Found::Unread(Some(why)) = &unreadable.found else {
            panic!("{fault:?}: {unreadable:?}");
        };
        assert!(
            why.starts_with("herald's record of the rule entries could not be read: "),
            "{fault:?}: {why}"
        );
        assert_eq!(marks(&unread), Vec::new(), "{fault:?}");
        assert!(!forge.lines().contains(&MERGE.to_owned()), "{fault:?}");
    }
}

#[test]
fn a_queue_that_cannot_be_read_again_once_a_rule_entered_a_head_keeps_the_mark_and_steps_nothing() {
    let store = healthy();
    let forge = github(HEAD, &[], 0).answering(
        "GET https://api.github.com/repos/o/r/branches/main",
        &[
            answer(
                200,
                &serde_json::json!({ "commit": { "sha": BASE }, "protected": false }),
            ),
            answer(502, &serde_json::json!({})),
        ],
    );
    let unread = read(&ruled("herald:merge"), (&store, &forge), true);
    assert!(
        matches!(&unread.found, Found::Unread(Some(why)) if !why.is_empty()),
        "{unread:?}"
    );
    assert_eq!(
        marks(&store),
        [(7, "deps".to_owned(), HEAD.to_owned(), true)]
    );
    assert!(!forge.lines().contains(&MERGE.to_owned()));
}

#[test]
fn a_rule_that_no_longer_stands_right_before_the_step_takes_the_pull_request_out_as_removed() {
    let store = healthy();
    let mut kept = RuleMarks::new(chat_key());
    kept.mark(
        7,
        RuleMark {
            id: 9,
            rule: "deps".to_owned(),
            head: HEAD.to_owned(),
            at: NOON.checked_sub(SignedDuration::from_hours(1)).unwrap(),
            into: true,
        },
    );
    pollster::block_on(store.inner.put_rule_marks(&kept, None)).unwrap();
    let forge = github(HEAD, &[], 0);
    assert_eq!(
        applied(&ruled("dependencies"), (&store, &forge), true),
        [Next::Acted(Acted::Left(Left::Removed))]
    );
    let left = pollster::block_on(store.inner.left_record(&LeftKey {
        api: GITHUB_API.to_owned(),
        repository: "o/r".to_owned(),
        number: 7,
    }))
    .unwrap()
    .unwrap()
    .value;
    assert_eq!(left.entered_by.as_deref(), Some("rule:deps"));
    assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
}
