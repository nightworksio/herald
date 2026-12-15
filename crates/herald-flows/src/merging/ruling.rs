//! A queue's rules judged on the open pull requests into its branch by the
//! run that takes its steps: each head a rule holds for, and no rule has
//! marked, entered by a mark herald keeps, and, on a queue the forge runs,
//! each entry whose rule no longer stands taken out by another. A dry run
//! says what it would mark. Herald's own queue judges a rule's entry again
//! right before each step (ADR-0124).

use std::fmt;

use herald_config::MergeQueue;
use herald_core::merging::{
    ChatKey, Enter, EnteredBy, Facts, MOST_ENTERED, Needs, Rule, RuleMark, RuleMarks, Runs, green,
};
use herald_kinds::{Candidate, Entered, MergeReader, RuleAsked, Unpolled};
use herald_ports::{Actions, Written};
use jiff::Timestamp;
use lunarlight_http::DynHttp;
use lunarlight_rand::Random;

use super::Due;
use super::chatting::chat_key;

/// How many random bytes a rule mark's id is drawn from.
const MARK_BYTES: usize = 8;

/// How many times a run writes the rule entries again after another
/// wrote them first.
const TRIES: usize = 3;

/// Why a rule's marks were not recorded where other runs kept writing the
/// repository's rule entries first.
pub const RULES_RACED: &str = "other runs kept writing the repository's rule entries first, so this run recorded none; the next run judges the rules again";

/// Why no random bytes came for a rule mark's id.
pub const UNDRAWN: &str = "the host drew no random bytes for the rule entry's id, so this run recorded none; the next run judges the rules again";

/// A rule's mark on a pull request that a run made, or a dry run would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruled {
    /// The pull request's number.
    pub number: u64,
    /// The rule's name.
    pub rule: String,
    /// Whether the mark enters the pull request; otherwise it takes it
    /// out, the rule no longer standing.
    pub into: bool,
    /// Whether it was recorded: none where the run records nothing, and
    /// why not where it could not be.
    pub recorded: Option<Result<(), String>>,
}

/// The rules `queue` enters pull requests by.
fn rules(queue: &MergeQueue) -> Vec<&Rule> {
    queue
        .enter
        .iter()
        .filter_map(|enter| match enter {
            Enter::Rule(rule) => Some(rule.as_ref()),
            _ => None,
        })
        .collect()
}

/// What `queue` asks of the facts read for `needs`, of the pull request
/// `number` where one is given.
const fn asked(queue: &MergeQueue, needs: Needs, number: Option<u64>) -> RuleAsked {
    RuleAsked {
        needs,
        least: queue.least,
        skew: queue.skew,
        number,
    }
}

/// `needs` without the facts that gate a rule's entry alone: its head's
/// checks and age.
const fn ungated(needs: Needs) -> Needs {
    Needs {
        checks: false,
        arrived: false,
        ..needs
    }
}

/// `candidate`'s facts, with whether its head is green on `queue` where
/// its checks were proved whole.
fn facts_of(queue: &MergeQueue, candidate: Candidate) -> Facts {
    let green = candidate
        .proved
        .filter(|proved| proved.whole)
        .map(|proved| green((&proved.checks, &proved.required), &queue.may_fail));
    Facts {
        green,
        ..candidate.facts
    }
}

/// The facts of the pull request `listed` with every fact `needs` names
/// read, through `read` for `queue`: those its listing gave where it names
/// none; none where it is no longer open.
async fn read_whole(
    (reader, http): (&dyn MergeReader, &dyn DynHttp),
    queue: &MergeQueue,
    listed: &Candidate,
    needs: Needs,
) -> Result<Option<Facts>, Unpolled> {
    if needs == Needs::default() {
        return Ok(Some(facts_of(queue, listed.clone())));
    }
    let asking = asked(queue, needs, Some(listed.number));
    let read = reader.candidates(http, &queue.branch, asking).await?;
    Ok(read
        .into_iter()
        .find(|read| read.head == listed.head)
        .map(|read| facts_of(queue, read)))
}

/// Whether the rule `name` of `queue` still stands on the pull request
/// `number` as of `now`, read through `read`: a rule `queue` no longer
/// names stands nowhere.
///
/// # Errors
///
/// Where its facts could not be read.
pub(super) async fn stands(
    read: (&dyn MergeReader, &dyn DynHttp),
    queue: &MergeQueue,
    (name, number): (&str, u64),
    now: Timestamp,
) -> Result<bool, Unpolled> {
    let Some(rule) = rules(queue).into_iter().find(|rule| rule.name == name) else {
        return Ok(false);
    };
    let asking = asked(queue, ungated(rule.needs()), Some(number));
    let read = read.0.candidates(read.1, &queue.branch, asking).await?;
    Ok(read
        .into_iter()
        .next()
        .is_some_and(|candidate| rule.stands(&facts_of(queue, candidate), now)))
}

/// What the run judges of `queue`'s rules on the open pull requests into
/// its branch as of `now`, read through `read`, `entries` being its
/// entries as read: the heads its rules enter, and on a queue the forge
/// runs the entries whose rule no longer stands, each with its head. A
/// head any rule marked is never marked again, and a draft or a pull
/// request already entered is left alone.
///
/// # Errors
///
/// Where the pull requests or herald's record of the rule entries could
/// not be read, or more than [`MOST_ENTERED`] pull requests would each be
/// read whole.
pub(super) async fn judged(
    read: (&dyn MergeReader, &dyn DynHttp),
    queue: &MergeQueue,
    (entries, marks): (&[Entered], Option<&RuleMarks>),
    now: Timestamp,
) -> Result<Vec<(Ruled, String)>, Unpolled> {
    let entering = rules(queue);
    if entering.is_empty() {
        return Ok(Vec::new());
    }
    let listed = read
        .0
        .candidates(read.1, &queue.branch, asked(queue, Needs::default(), None))
        .await?;
    let mut ruled = Vec::new();
    if queue.runs == Runs::Forge {
        for entered in entries {
            let EnteredBy::Rule(name) = &entered.gesture.entered_by else {
                continue;
            };
            if !stands(read, queue, (name, entered.number), now).await? {
                ruled.push((unmarked(entered.number, name, false), entered.head.clone()));
            }
        }
    }
    let unmarked_heads = listed.iter().filter(|candidate| {
        !candidate.draft
            && !entries
                .iter()
                .any(|entered| entered.number == candidate.number)
            && !marks.is_some_and(|marks| marked(marks, candidate))
    });
    let mut whole_reads = 0usize;
    for candidate in unmarked_heads {
        let may: Vec<&Rule> = entering
            .iter()
            .copied()
            .filter(|rule| rule.may_hold(&candidate.facts, now))
            .collect();
        if may.is_empty() {
            continue;
        }
        let needs = may
            .iter()
            .fold(Needs::default(), |needs, rule| needs.and(rule.needs()));
        if needs != Needs::default() {
            whole_reads += 1;
            if whole_reads > MOST_ENTERED {
                return Err(Unpolled::Unreadable(format!(
                    "more than {MOST_ENTERED} open pull requests into the branch would each be read whole for a rule, and herald reads no more"
                )));
            }
        }
        let Some(facts) = read_whole(read, queue, candidate, needs).await? else {
            continue;
        };
        if let Some(rule) = may.iter().find(|rule| rule.holds(&facts, now)) {
            ruled.push((
                unmarked(candidate.number, &rule.name, true),
                candidate.head.clone(),
            ));
        }
    }
    Ok(ruled)
}

/// A mark of the rule `name` on the pull request `number`, entering it
/// where `into` holds, not yet recorded.
fn unmarked(number: u64, name: &str, into: bool) -> Ruled {
    Ruled {
        number,
        rule: name.to_owned(),
        into,
        recorded: None,
    }
}

/// Whether any rule marked `candidate`'s head in `marks`.
fn marked(marks: &RuleMarks, candidate: &Candidate) -> bool {
    marks
        .pulls
        .get(&candidate.number)
        .is_some_and(|kept| kept.iter().any(|mark| mark.head == candidate.head))
}

/// The rule entries `store` keeps for `queue`'s repository.
///
/// # Errors
///
/// Where they could not be read.
pub(super) async fn kept<A: Actions>(
    store: &A,
    queue: &MergeQueue,
) -> Result<Option<RuleMarks>, Unpolled> {
    store
        .rule_marks(&chat_key(queue))
        .await
        .map(|kept| kept.map(|kept| kept.value))
        .map_err(|error| unread(&error))
}

/// `ruled`, each mark recorded in `store` for the repository of `queue`
/// as of `now` with an id `signer` draws, all in one write by
/// compare-and-set.
pub(super) async fn recorded<A: Actions, G: Random>(
    (store, signer): (&A, &G),
    queue: &MergeQueue,
    ruled: Vec<(Ruled, String)>,
    now: Timestamp,
) -> Vec<Ruled> {
    if ruled.is_empty() {
        return Vec::new();
    }
    let key = chat_key(queue);
    let outcome = match drawn(signer, &ruled, now) {
        Some(marks) => written(store, &key, &marks).await,
        None => Err(UNDRAWN.to_owned()),
    };
    ruled
        .into_iter()
        .map(|(ruled, _)| Ruled {
            recorded: Some(outcome.clone()),
            ..ruled
        })
        .collect()
}

/// Each of `ruled` as a mark made at `now`, its id drawn by `signer`;
/// none where the host drew no random bytes.
fn drawn<G: Random>(
    signer: &G,
    ruled: &[(Ruled, String)],
    now: Timestamp,
) -> Option<Vec<(u64, RuleMark)>> {
    let mut marks = Vec::with_capacity(ruled.len());
    for (ruled, head) in ruled {
        let id = signer
            .bytes(MARK_BYTES)
            .ok()
            .and_then(|bytes| <[u8; MARK_BYTES]>::try_from(bytes).ok())
            .map(u64::from_be_bytes)?;
        let mark = RuleMark {
            id,
            rule: ruled.rule.clone(),
            head: head.clone(),
            at: now,
            into: ruled.into,
        };
        marks.push((ruled.number, mark));
    }
    Some(marks)
}

/// `marks` written to the rule entries `store` keeps for `key`, the same
/// head never marked twice by one rule.
async fn written<A: Actions>(
    store: &A,
    key: &ChatKey,
    marks: &[(u64, RuleMark)],
) -> Result<(), String> {
    for _ in 0..TRIES {
        let kept = store
            .rule_marks(key)
            .await
            .map_err(|error| unread(&error).into_reason())?;
        let version = kept.as_ref().map(|kept| kept.version);
        let mut kept = kept.map_or_else(|| RuleMarks::new(key.clone()), |kept| kept.value);
        for (number, mark) in marks {
            let twice = mark.into && kept.marked(*number, (&mark.rule, &mark.head));
            if !twice {
                kept.mark(*number, mark.clone());
            }
        }
        match store.put_rule_marks(&kept, version).await {
            Ok(Written::Written(_)) => return Ok(()),
            Ok(Written::Conflict) => {}
            Err(error) => {
                return Err(format!(
                    "herald's record of the rule entries could not be written: {error}"
                ));
            }
        }
    }
    Err(RULES_RACED.to_owned())
}

/// Why herald's record of the rule entries could not be read, as `error`
/// says.
fn unread(error: &impl fmt::Display) -> Unpolled {
    Unpolled::Unreadable(format!(
        "herald's record of the rule entries could not be read: {error}"
    ))
}

/// `queue`'s rules judged as of `now` on the pull requests into its branch,
/// read through `reader` with its entries read as `due`, each mark
/// recorded in `store` with an id `signer` draws where `applying`: with
/// `due` again where no mark was recorded, so the queue is read afresh
/// where one was.
///
/// # Errors
///
/// Where the pull requests or herald's record of the rule entries could
/// not be read.
pub(super) async fn queue_ruled<A: Actions, G: Random>(
    reader: (&dyn MergeReader, &dyn DynHttp),
    queue: &MergeQueue,
    (store, signer, applying): (Option<&A>, &G, bool),
    due: Due,
    now: Timestamp,
) -> Result<(Option<Due>, Vec<Ruled>), Unpolled> {
    if rules(queue).is_empty() {
        return Ok((Some(due), Vec::new()));
    }
    let marks = match store {
        Some(store) => kept(store, queue).await?,
        None => None,
    };
    let entries: Vec<Entered> = due
        .judged
        .iter()
        .map(|(judged, _)| judged.entered.clone())
        .collect();
    let judging = judged(reader, queue, (&entries, marks.as_ref()), now).await?;
    let Some(store) = store.filter(|_| applying) else {
        let ruled = withheld_rules(&due, judging.into_iter().map(|(ruled, _)| ruled).collect());
        return Ok((Some(due), ruled));
    };
    let ruled = recorded((store, signer), queue, judging, now).await;
    let written = ruled
        .iter()
        .any(|ruled| matches!(ruled.recorded, Some(Ok(()))));
    let ruled = withheld_rules(&due, ruled);
    Ok(((!written).then_some(due), ruled))
}

/// `ruled`, none where the queue's entries are withheld from what is said.
fn withheld_rules(due: &Due, ruled: Vec<Ruled>) -> Vec<Ruled> {
    if due.withheld.is_some() {
        Vec::new()
    } else {
        ruled
    }
}

#[cfg(test)]
mod tests;
