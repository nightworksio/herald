//! The record of each re-run an operator applied, one record per run and
//! head in one directory (ADR-0068), and of each gesture that queued a pull
//! request, one record per gesture in another, of the last time each pull
//! request left herald's own queue, one record per pull request in a third,
//! and of the pull request in flight on each branch, one record per branch
//! in a fourth (ADR-0087), and of each offer a post's button names, one
//! record per offer in a fifth, of each snooze a press made, one record per
//! rule and pull request in a sixth, and of the chat gestures that queue
//! pull requests, one record per repository in a seventh (ADR-0098), and of
//! each person's sealed Approve token, one record per source and person in
//! an eighth (ADR-0110).

use herald_core::merging::{
    ChatKey, ChatMarks, Flight, FlightKey, GestureKey, GestureRecord, LeftKey, LeftRecord,
    RuleMarks,
};
use herald_core::{
    ApproveToken, ApproveTokenKey, Offer, OfferId, RerunRecord, RunKey, SnoozeKey, Snoozed,
};
use herald_ports::{Actions, StoreError, Version, Versioned, Written};

use super::RecordStore;
use crate::paths;
use crate::records::RecordBackend;

impl<R: RecordBackend> Actions for RecordStore<R> {
    async fn action(&self, key: &RunKey) -> Result<Option<Versioned<RerunRecord>>, StoreError> {
        self.record(&paths::action(key)).await
    }

    async fn put_action(
        &self,
        action: &RerunRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::action(&action.key), action, expected)
            .await
    }

    async fn gesture(
        &self,
        key: &GestureKey,
    ) -> Result<Option<Versioned<GestureRecord>>, StoreError> {
        self.record(&paths::gesture(key)).await
    }

    async fn put_gesture(
        &self,
        gesture: &GestureRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::gesture(&gesture.key), gesture, expected)
            .await
    }

    async fn left_record(
        &self,
        key: &LeftKey,
    ) -> Result<Option<Versioned<LeftRecord>>, StoreError> {
        self.record(&paths::left(key)).await
    }

    async fn put_left_record(
        &self,
        left: &LeftRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::left(&left.key), left, expected)
            .await
    }

    async fn flight(&self, key: &FlightKey) -> Result<Option<Versioned<Flight>>, StoreError> {
        self.record(&paths::flight(key)).await
    }

    async fn put_flight(
        &self,
        flight: &Flight,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::flight(&flight.key), flight, expected)
            .await
    }

    async fn offer(&self, id: &OfferId) -> Result<Option<Versioned<Offer>>, StoreError> {
        self.record(&paths::offer(id)).await
    }

    async fn put_offer(
        &self,
        offer: &Offer,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::offer(&offer.id), offer, expected)
            .await
    }

    async fn snoozed(&self, key: &SnoozeKey) -> Result<Option<Versioned<Snoozed>>, StoreError> {
        self.record(&paths::snoozed(key)).await
    }

    async fn put_snoozed(
        &self,
        snoozed: &Snoozed,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::snoozed(&snoozed.key), snoozed, expected)
            .await
    }

    async fn chat_marks(&self, key: &ChatKey) -> Result<Option<Versioned<ChatMarks>>, StoreError> {
        self.record(&paths::chat_marks(key)).await
    }

    async fn put_chat_marks(
        &self,
        marks: &ChatMarks,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::chat_marks(&marks.key), marks, expected)
            .await
    }

    async fn rule_marks(&self, key: &ChatKey) -> Result<Option<Versioned<RuleMarks>>, StoreError> {
        self.record(&paths::rule_marks(key)).await
    }

    async fn put_rule_marks(
        &self,
        marks: &RuleMarks,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::rule_marks(&marks.key), marks, expected)
            .await
    }

    async fn approve_token(
        &self,
        key: &ApproveTokenKey,
    ) -> Result<Option<Versioned<ApproveToken>>, StoreError> {
        self.record(&paths::approve_token(key)).await
    }

    async fn put_approve_token(
        &self,
        token: &ApproveToken,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::approve_token(&token.key), token, expected)
            .await
    }

    async fn forget_approve_token(&self, key: &ApproveTokenKey) -> Result<(), StoreError> {
        self.removed(&paths::approve_token(key)).await
    }
}
