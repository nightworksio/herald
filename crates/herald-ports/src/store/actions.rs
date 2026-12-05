//! The record of each re-run an operator applies, and of each gesture that
//! queued a pull request, written with compare-and-set before the call, of
//! the last time each pull request left herald's own queue, of the pull
//! request it has in flight on each branch, of each offer a post's button
//! names, of each snooze a press made, and of each person's Approve token
//! (ADR-0068, ADR-0087, ADR-0098, ADR-0110).

use std::future::{Future, ready};

use herald_core::merging::{ChatKey, ChatMarks, RuleMarks};
use herald_core::merging::{Flight, FlightKey, GestureKey, GestureRecord, LeftKey, LeftRecord};
use herald_core::{
    ApproveToken, ApproveTokenKey, Offer, OfferId, RerunRecord, RunKey, SnoozeKey, Snoozed,
};

use super::{Held, StoreError, Unkept, Version, Versioned, Written};

/// One record per run and head herald was asked to re-run, written as new
/// before the call, so two applies racing or a crash after the call never
/// lead to a second re-run (ADR-0068).
pub trait Actions: Sync {
    /// The record of the run `key`, where one is kept.
    fn action(
        &self,
        key: &RunKey,
    ) -> impl Future<Output = Result<Option<Versioned<RerunRecord>>, StoreError>> + Send;

    /// Writes `action` if its stored record is at `expected`, or absent
    /// when `expected` is `None`.
    fn put_action(
        &self,
        action: &RerunRecord,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// The record of the gesture `key` that queued a pull request, where
    /// one is kept (ADR-0087).
    fn gesture(
        &self,
        key: &GestureKey,
    ) -> impl Future<Output = Result<Option<Versioned<GestureRecord>>, StoreError>> + Send;

    /// Writes `gesture` if its stored record is at `expected`, or absent
    /// when `expected` is `None`.
    fn put_gesture(
        &self,
        gesture: &GestureRecord,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// The record of the last time the pull request `key` left herald's own
    /// queue, where one is kept (ADR-0087).
    fn left_record(
        &self,
        key: &LeftKey,
    ) -> impl Future<Output = Result<Option<Versioned<LeftRecord>>, StoreError>> + Send;

    /// Writes `left` if its stored record is at `expected`, or absent when
    /// `expected` is `None`.
    fn put_left_record(
        &self,
        left: &LeftRecord,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// The record of the pull request herald's own queue has in flight on
    /// the branch `key`, where one is kept (ADR-0087).
    fn flight(
        &self,
        key: &FlightKey,
    ) -> impl Future<Output = Result<Option<Versioned<Flight>>, StoreError>> + Send;

    /// Writes `flight` if its stored record is at `expected`, or absent
    /// when `expected` is `None`.
    fn put_flight(
        &self,
        flight: &Flight,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// The offer `id`, where one is kept (ADR-0098).
    fn offer(
        &self,
        id: &OfferId,
    ) -> impl Future<Output = Result<Option<Versioned<Offer>>, StoreError>> + Send;

    /// Writes `offer` if its stored record is at `expected`, or absent when
    /// `expected` is `None`.
    fn put_offer(
        &self,
        offer: &Offer,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// The snooze `key` of a rule's nudges, where one is kept (ADR-0098).
    fn snoozed(
        &self,
        key: &SnoozeKey,
    ) -> impl Future<Output = Result<Option<Versioned<Snoozed>>, StoreError>> + Send;

    /// Writes `snoozed` if its stored record is at `expected`, or absent
    /// when `expected` is `None`.
    fn put_snoozed(
        &self,
        snoozed: &Snoozed,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// The chat gestures kept for the repository `key`, where any are
    /// (ADR-0098).
    fn chat_marks(
        &self,
        key: &ChatKey,
    ) -> impl Future<Output = Result<Option<Versioned<ChatMarks>>, StoreError>> + Send;

    /// Writes `marks` if its stored record is at `expected`, or absent when
    /// `expected` is `None`.
    fn put_chat_marks(
        &self,
        marks: &ChatMarks,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// The entries the rules made in the repository `key`, where any are
    /// kept (ADR-0124).
    fn rule_marks(
        &self,
        key: &ChatKey,
    ) -> impl Future<Output = Result<Option<Versioned<RuleMarks>>, StoreError>> + Send;

    /// Writes `marks` if its stored record is at `expected`, or absent when
    /// `expected` is `None`.
    fn put_rule_marks(
        &self,
        marks: &RuleMarks,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// The Approve token `key` keeps, where one is kept (ADR-0110).
    fn approve_token(
        &self,
        key: &ApproveTokenKey,
    ) -> impl Future<Output = Result<Option<Versioned<ApproveToken>>, StoreError>> + Send;

    /// Writes `token` if its stored record is at `expected`, or absent when
    /// `expected` is `None`.
    fn put_approve_token(
        &self,
        token: &ApproveToken,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// Forgets the Approve token `key` keeps, where one is kept.
    fn forget_approve_token(
        &self,
        key: &ApproveTokenKey,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
}

impl Actions for Unkept {
    fn action(
        &self,
        _: &RunKey,
    ) -> impl Future<Output = Result<Option<Versioned<RerunRecord>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_action(
        &self,
        _: &RerunRecord,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn gesture(
        &self,
        _: &GestureKey,
    ) -> impl Future<Output = Result<Option<Versioned<GestureRecord>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_gesture(
        &self,
        _: &GestureRecord,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn left_record(
        &self,
        _: &LeftKey,
    ) -> impl Future<Output = Result<Option<Versioned<LeftRecord>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_left_record(
        &self,
        _: &LeftRecord,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn flight(
        &self,
        _: &FlightKey,
    ) -> impl Future<Output = Result<Option<Versioned<Flight>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_flight(
        &self,
        _: &Flight,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn offer(
        &self,
        _: &OfferId,
    ) -> impl Future<Output = Result<Option<Versioned<Offer>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_offer(
        &self,
        _: &Offer,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn snoozed(
        &self,
        _: &SnoozeKey,
    ) -> impl Future<Output = Result<Option<Versioned<Snoozed>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_snoozed(
        &self,
        _: &Snoozed,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn chat_marks(
        &self,
        _: &ChatKey,
    ) -> impl Future<Output = Result<Option<Versioned<ChatMarks>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_chat_marks(
        &self,
        _: &ChatMarks,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn rule_marks(
        &self,
        _: &ChatKey,
    ) -> impl Future<Output = Result<Option<Versioned<RuleMarks>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_rule_marks(
        &self,
        _: &RuleMarks,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn approve_token(
        &self,
        _: &ApproveTokenKey,
    ) -> impl Future<Output = Result<Option<Versioned<ApproveToken>>, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn put_approve_token(
        &self,
        _: &ApproveToken,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }

    fn forget_approve_token(
        &self,
        _: &ApproveTokenKey,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        ready(Err(Held::Actions.unsupported()))
    }
}
