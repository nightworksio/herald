use herald_core::merging::{
    ChatKey, ChatMark, ChatMarks, Flight, FlightKey, GestureKey, GestureRecord, HandOff, HandedOff,
    LeftKey, LeftRecord, Made, RuleMark, RuleMarks,
};
use herald_core::{
    ApproveToken, ApproveTokenKey, Confirm, DestinationName, OFFER_BYTES, Offer, OfferId, Reran,
    RerunRecord, RunKey, SnoozeKey, Snoozed, Target, Verb,
};
use herald_core::{Dequeued, Left};
use herald_ports::{Actions, StoreError, Written};

use super::{Checks, NOON};

/// The job `job` of the run `run` of `o/r` on the head `head`.
pub(super) fn run(run: &str, job: &str, head: &str) -> RunKey {
    RunKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
        run: run.to_owned(),
        job: job.to_owned(),
        head: head.to_owned(),
    }
}

/// The record of a re-run of `key` that came to `outcome`.
pub(super) fn action(key: RunKey, outcome: Reran) -> RerunRecord {
    RerunRecord {
        key,
        operator: "octocat".to_owned(),
        credential: "HERALD_RERUN".to_owned(),
        at: NOON,
        reruns: 0,
        outcome,
    }
}

/// Whether the record of each re-run is kept per job and head, written as
/// new only once, so two applies racing never both make the call.
pub(super) async fn actions<S: Actions>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    let key = run("7", "70", "abc");
    checks.ensure(
        store.action(&key).await?.is_none(),
        "a new store holds the record of a re-run",
    );
    let calling = action(key.clone(), Reran::Calling);
    let version = checks.written(store.put_action(&calling, None).await?);
    checks.ensure(
        store
            .action(&key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((calling.clone(), version)),
        "the record of a re-run read back otherwise",
    );
    checks.ensure(
        store.put_action(&calling, None).await? == Written::Conflict,
        "the record of a re-run was written as new over one that exists",
    );
    let rerun = action(key.clone(), Reran::Rerun);
    let next = checks.written(store.put_action(&rerun, Some(version)).await?);
    checks.ensure(
        store.put_action(&calling, Some(version)).await? == Written::Conflict,
        "the record of a re-run was written over a stale version",
    );
    checks.ensure(
        store
            .action(&key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((rerun, next)),
        "the record of a re-run did not read back as last written",
    );
    let moved = run("7", "70", "def");
    checks.ensure(
        store.action(&moved).await?.is_none(),
        "the record of a re-run on one head was read for another",
    );
    let other = run("7", "71", "abc");
    checks.ensure(
        store.action(&other).await?.is_none(),
        "the record of a re-run of one job was read for another",
    );
    Ok(())
}

/// The gesture on pull request 7 of `o/r` the forge names by the id `id`.
pub(super) fn gestured(id: u64) -> GestureKey {
    GestureKey {
        api: "https://api.github.com".to_owned(),
        repository: "o/r".to_owned(),
        number: 7,
        gesture: id,
        made: Made::Forge,
    }
}

/// The record of the gesture `key`, its head first seen and, where
/// `outcome` names one, its hand-off.
pub(super) fn gesture(key: GestureKey, outcome: Option<HandedOff>) -> GestureRecord {
    GestureRecord {
        key,
        by: "w".to_owned(),
        at: NOON,
        queue: "main".to_owned(),
        seen: "abc".to_owned(),
        seen_at: NOON,
        hand_off: outcome.map(|outcome| HandOff {
            head: "abc".to_owned(),
            base: "def".to_owned(),
            credential: "HERALD_MERGE".to_owned(),
            at: NOON,
            outcome,
        }),
        taken_out: Vec::new(),
        own: herald_core::merging::Own::default(),
        entered_by: None,
    }
}

/// Whether the record of each gesture that queued a pull request is kept
/// per gesture, written as new only once, so two runs racing never both
/// hand it over.
pub(super) async fn gestures<S: Actions>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    let key = gestured(0);
    checks.ensure(
        store.gesture(&key).await?.is_none(),
        "a new store holds the record of a gesture",
    );
    let calling = gesture(key.clone(), Some(HandedOff::Calling));
    let version = checks.written(store.put_gesture(&calling, None).await?);
    checks.ensure(
        store.put_gesture(&calling, None).await? == Written::Conflict,
        "the record of a gesture was written as new over one that exists",
    );
    let queued = gesture(key.clone(), Some(HandedOff::Queued));
    let next = checks.written(store.put_gesture(&queued, Some(version)).await?);
    checks.ensure(
        store.put_gesture(&calling, Some(version)).await? == Written::Conflict,
        "the record of a gesture was written over a stale version",
    );
    checks.ensure(
        store
            .gesture(&key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((queued, next)),
        "the record of a gesture did not read back as last written",
    );
    checks.ensure(
        store.gesture(&gestured(1)).await?.is_none(),
        "the record of one gesture was read for another id",
    );
    let again = GestureKey {
        repository: "o/s".to_owned(),
        ..key
    };
    checks.ensure(
        store.gesture(&again).await?.is_none(),
        "the record of one gesture was read for one in another repository with its id",
    );
    Ok(())
}

/// The record of pull request `number` of `o/r` having last left herald's
/// own queue for the gesture `gesture` with `reason`.
pub(super) fn left(number: u64, gesture: u64, reason: Dequeued) -> LeftRecord {
    LeftRecord {
        key: LeftKey {
            api: "https://api.github.com".to_owned(),
            repository: "o/r".to_owned(),
            number,
        },
        gesture,
        left: Left { at: NOON, reason },
        entered_by: None,
    }
}

/// Whether the record of each pull request's last leaving of herald's own
/// queue is kept per pull request and written with compare-and-set, so a
/// later leaving replaces it and a stale one never does.
pub(super) async fn lefts<S: Actions>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    let moved = left(7, 0, Dequeued::HeadMoved);
    checks.ensure(
        store.left_record(&moved.key).await?.is_none(),
        "a new store holds the record of a pull request leaving herald's queue",
    );
    let version = checks.written(store.put_left_record(&moved, None).await?);
    checks.ensure(
        store.put_left_record(&moved, None).await? == Written::Conflict,
        "the record of a pull request leaving herald's queue was written as new over one that exists",
    );
    let unread = left(7, 1, Dequeued::Unread);
    let next = checks.written(store.put_left_record(&unread, Some(version)).await?);
    checks.ensure(
        store.put_left_record(&moved, Some(version)).await? == Written::Conflict,
        "the record of a pull request leaving herald's queue was written over a stale version",
    );
    checks.ensure(
        store
            .left_record(&moved.key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((unread, next)),
        "the record of a pull request leaving herald's queue did not read back as last written",
    );
    checks.ensure(
        store
            .left_record(&left(8, 0, Dequeued::Unread).key)
            .await?
            .is_none(),
        "the record of one pull request leaving herald's queue was read for another",
    );
    Ok(())
}

/// The record of the gesture `gesture` in flight on the branch `branch` of
/// `o/r`.
pub(super) fn flown(branch: &str, gesture: u64) -> Flight {
    Flight {
        key: FlightKey {
            api: "https://api.github.com".to_owned(),
            repository: "o/r".to_owned(),
            branch: branch.to_owned(),
        },
        gesture: gestured(gesture),
        at: NOON,
        until: NOON,
    }
}

/// Whether the record of the pull request in flight on each branch is kept
/// per branch and written with compare-and-set, so of two runs claiming a
/// branch one alone does.
pub(super) async fn flights<S: Actions>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    let first = flown("main", 70);
    checks.ensure(
        store.flight(&first.key).await?.is_none(),
        "a new store holds the record of a pull request in flight",
    );
    let version = checks.written(store.put_flight(&first, None).await?);
    checks.ensure(
        store.put_flight(&first, None).await? == Written::Conflict,
        "the record of a pull request in flight was written as new over one that exists",
    );
    let second = flown("main", 71);
    let next = checks.written(store.put_flight(&second, Some(version)).await?);
    checks.ensure(
        store.put_flight(&first, Some(version)).await? == Written::Conflict,
        "the record of a pull request in flight was written over a stale version",
    );
    checks.ensure(
        store
            .flight(&first.key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((second, next)),
        "the record of a pull request in flight did not read back as last written",
    );
    checks.ensure(
        store.flight(&flown("next", 70).key).await?.is_none(),
        "the record of the pull request in flight on one branch was read for another",
    );
    Ok(())
}

/// The offer drawn from `byte` repeated, on the post `message`.
pub(super) fn offered(byte: u8, message: &str) -> Offer {
    Offer {
        id: OfferId::drawn([byte; OFFER_BYTES]),
        verb: Verb::Review,
        destination: DestinationName::new("team"),
        workspace: "T0123456789".to_owned(),
        channel: "C0123456789".to_owned(),
        message: message.to_owned(),
        target: Target {
            host: "github.com".to_owned(),
            repository: "o/r".to_owned(),
            number: 7,
            head: Some("abc".to_owned()),
            page: "https://github.com/o/r/pull/7/files".to_owned(),
            source: None,
            rule: None,
            job: None,
        },
        expires: NOON,
        confirm: Confirm::SignIn,
        snoozes: None,
        signing: std::collections::BTreeMap::new(),
        handing: std::collections::BTreeMap::new(),
        pressed: None,
        route: None,
    }
}

/// Whether each offer is kept by its id and written with compare-and-set,
/// so of two presses racing only the first moves it to pressed.
pub(super) async fn offers<S: Actions>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    let offer = offered(1, "1");
    checks.ensure(
        store.offer(&offer.id).await?.is_none(),
        "a new store holds an offer",
    );
    let version = checks.written(store.put_offer(&offer, None).await?);
    checks.ensure(
        store.put_offer(&offer, None).await? == Written::Conflict,
        "an offer was written as new over one that exists",
    );
    let pressed = Offer {
        pressed: Some(NOON),
        ..offer.clone()
    };
    let next = checks.written(store.put_offer(&pressed, Some(version)).await?);
    checks.ensure(
        store.put_offer(&offer, Some(version)).await? == Written::Conflict,
        "an offer was written over a stale version",
    );
    let read = store
        .offer(&offer.id)
        .await?
        .map(|read| (read.value, read.version));
    checks.ensure(
        read.as_ref()
            .is_some_and(|(value, _)| value.pressed == Some(NOON)),
        "an offer moved to pressed did not read back as pressed",
    );
    checks.ensure(
        read == Some((pressed, next)),
        "an offer did not read back as last written",
    );
    checks.ensure(
        store.offer(&offered(2, "1").id).await?.is_none(),
        "one offer was read for another id",
    );
    Ok(())
}

/// The snooze of the rule `stale`'s nudges of `o/r#number`.
pub(super) fn snoozing(number: u64) -> SnoozeKey {
    SnoozeKey {
        rule: "stale".to_owned(),
        host: "github.com".to_owned(),
        repository: "o/r".to_owned(),
        number,
    }
}

/// Whether each snooze is kept by its rule and pull request and written
/// with compare-and-set.
pub(super) async fn snoozes<S: Actions>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    let snoozed = Snoozed {
        key: snoozing(7),
        until: NOON,
        by: "octocat".to_owned(),
    };
    checks.ensure(
        store.snoozed(&snoozed.key).await?.is_none(),
        "a new store holds a snooze",
    );
    let version = checks.written(store.put_snoozed(&snoozed, None).await?);
    checks.ensure(
        store.put_snoozed(&snoozed, None).await? == Written::Conflict,
        "a snooze was written as new over one that exists",
    );
    let later = Snoozed {
        by: "hubot".to_owned(),
        ..snoozed.clone()
    };
    let next = checks.written(store.put_snoozed(&later, Some(version)).await?);
    checks.ensure(
        store.put_snoozed(&snoozed, Some(version)).await? == Written::Conflict,
        "a snooze was written over a stale version",
    );
    checks.ensure(
        store
            .snoozed(&later.key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((later, next)),
        "a snooze did not read back as last written",
    );
    checks.ensure(
        store.snoozed(&snoozing(8)).await?.is_none(),
        "the snooze of one pull request was read for another",
    );
    Ok(())
}

/// The chat gestures of the repository `repository` on GitHub.
pub(super) fn chatting(repository: &str) -> ChatKey {
    ChatKey {
        api: "https://api.github.com".to_owned(),
        repository: repository.to_owned(),
    }
}

/// Whether each repository's chat gestures are kept apart and written with
/// compare-and-set.
pub(super) async fn chats<S: Actions>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    let mut marks = ChatMarks::new(chatting("o/r"));
    checks.ensure(
        store.chat_marks(&marks.key).await?.is_none(),
        "a new store holds chat gestures",
    );
    let version = checks.written(store.put_chat_marks(&marks, None).await?);
    checks.ensure(
        store.put_chat_marks(&marks, None).await? == Written::Conflict,
        "chat gestures were written as new over those that exist",
    );
    let first = marks.clone();
    marks.mark(
        7,
        ChatMark {
            id: 70,
            into: true,
            by: "octocat".to_owned(),
            at: NOON,
            head: Some("abc".to_owned()),
            destination: "team".to_owned(),
            user: "U1".to_owned(),
        },
    );
    let next = checks.written(store.put_chat_marks(&marks, Some(version)).await?);
    checks.ensure(
        store.put_chat_marks(&first, Some(version)).await? == Written::Conflict,
        "chat gestures were written over a stale version",
    );
    checks.ensure(
        store
            .chat_marks(&marks.key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((marks, next)),
        "chat gestures did not read back as last written",
    );
    checks.ensure(
        store.chat_marks(&chatting("o/s")).await?.is_none(),
        "the chat gestures of one repository were read for another",
    );
    Ok(())
}

/// Whether each repository's rule entries are kept apart and written with
/// compare-and-set.
pub(super) async fn rules<S: Actions>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    let mut marks = RuleMarks::new(chatting("o/r"));
    checks.ensure(
        store.rule_marks(&marks.key).await?.is_none(),
        "a new store holds rule entries",
    );
    let version = checks.written(store.put_rule_marks(&marks, None).await?);
    checks.ensure(
        store.put_rule_marks(&marks, None).await? == Written::Conflict,
        "rule entries were written as new over those that exist",
    );
    let first = marks.clone();
    marks.mark(
        7,
        RuleMark {
            id: 70,
            rule: "upgrades".to_owned(),
            head: "abc".to_owned(),
            at: NOON,
            into: true,
        },
    );
    let next = checks.written(store.put_rule_marks(&marks, Some(version)).await?);
    checks.ensure(
        store.put_rule_marks(&first, Some(version)).await? == Written::Conflict,
        "rule entries were written over a stale version",
    );
    checks.ensure(
        store
            .rule_marks(&marks.key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((marks, next)),
        "rule entries did not read back as last written",
    );
    checks.ensure(
        store.rule_marks(&chatting("o/s")).await?.is_none(),
        "the rule entries of one repository were read for another",
    );
    Ok(())
}

/// The Approve token of the person `person` on the source `gitlab`.
pub(super) fn tokened(person: &str) -> ApproveTokenKey {
    ApproveTokenKey {
        source: "gitlab".to_owned(),
        person: person.to_owned(),
    }
}

/// Whether each Approve token is kept by its source and person, written
/// with compare-and-set, and forgotten (ADR-0110).
pub(super) async fn approve_tokens<S: Actions>(
    store: &S,
    checks: &mut Checks,
) -> Result<(), StoreError> {
    let token = ApproveToken::new(tokened("ada"), b"sealed", NOON, (None, None));
    checks.ensure(
        store.approve_token(&token.key).await?.is_none(),
        "a new store holds an Approve token",
    );
    let version = checks.written(store.put_approve_token(&token, None).await?);
    checks.ensure(
        store.put_approve_token(&token, None).await? == Written::Conflict,
        "an Approve token was written as new over one that exists",
    );
    let replaced = ApproveToken::new(tokened("ada"), b"resealed", NOON, (Some(NOON), Some(42)));
    let next = checks.written(store.put_approve_token(&replaced, Some(version)).await?);
    checks.ensure(
        store.put_approve_token(&token, Some(version)).await? == Written::Conflict,
        "an Approve token was written over a stale version",
    );
    checks.ensure(
        store
            .approve_token(&replaced.key)
            .await?
            .map(|read| (read.value, read.version))
            == Some((replaced.clone(), next)),
        "an Approve token did not read back as last written",
    );
    checks.ensure(
        store.approve_token(&tokened("grace")).await?.is_none(),
        "one person's Approve token was read for another",
    );
    store.forget_approve_token(&replaced.key).await?;
    checks.ensure(
        store.approve_token(&replaced.key).await?.is_none(),
        "a forgotten Approve token was still read",
    );
    store.forget_approve_token(&replaced.key).await?;
    Ok(())
}
