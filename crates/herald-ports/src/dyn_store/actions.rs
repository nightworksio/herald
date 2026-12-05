//! The record of each re-run, of each gesture, of each pull request's last
//! leaving of herald's own queue and of the pull request in flight on each
//! branch, read and written through an erased store (ADR-0068, ADR-0087).

use herald_core::merging::{ChatKey, ChatMarks, RuleMarks};
use herald_core::merging::{Flight, FlightKey, GestureKey, GestureRecord, LeftKey, LeftRecord};
use herald_core::{
    ApproveToken, ApproveTokenKey, Offer, OfferId, RerunRecord, RunKey, SnoozeKey, Snoozed,
};

use super::DynStore;
use crate::erased::{Boxed, Erased};
use crate::store::{Actions, Store, StoreError, Version, Versioned, Written};

/// [`Actions`], boxed so a store object answers it.
pub trait DynActions: Sync {
    /// [`Actions::action`].
    fn action_boxed<'a>(
        &'a self,
        key: &'a RunKey,
    ) -> Boxed<'a, Result<Option<Versioned<RerunRecord>>, StoreError>>;

    /// [`Actions::put_action`].
    fn put_action_boxed<'a>(
        &'a self,
        action: &'a RerunRecord,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::gesture`].
    fn gesture_boxed<'a>(
        &'a self,
        key: &'a GestureKey,
    ) -> Boxed<'a, Result<Option<Versioned<GestureRecord>>, StoreError>>;

    /// [`Actions::put_gesture`].
    fn put_gesture_boxed<'a>(
        &'a self,
        gesture: &'a GestureRecord,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::left_record`].
    fn left_record_boxed<'a>(
        &'a self,
        key: &'a LeftKey,
    ) -> Boxed<'a, Result<Option<Versioned<LeftRecord>>, StoreError>>;

    /// [`Actions::put_left_record`].
    fn put_left_record_boxed<'a>(
        &'a self,
        left: &'a LeftRecord,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::flight`].
    fn flight_boxed<'a>(
        &'a self,
        key: &'a FlightKey,
    ) -> Boxed<'a, Result<Option<Versioned<Flight>>, StoreError>>;

    /// [`Actions::put_flight`].
    fn put_flight_boxed<'a>(
        &'a self,
        flight: &'a Flight,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::offer`].
    fn offer_boxed<'a>(
        &'a self,
        id: &'a OfferId,
    ) -> Boxed<'a, Result<Option<Versioned<Offer>>, StoreError>>;

    /// [`Actions::put_offer`].
    fn put_offer_boxed<'a>(
        &'a self,
        offer: &'a Offer,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::snoozed`].
    fn snoozed_boxed<'a>(
        &'a self,
        key: &'a SnoozeKey,
    ) -> Boxed<'a, Result<Option<Versioned<Snoozed>>, StoreError>>;

    /// [`Actions::put_snoozed`].
    fn put_snoozed_boxed<'a>(
        &'a self,
        snoozed: &'a Snoozed,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::chat_marks`].
    fn chat_marks_boxed<'a>(
        &'a self,
        key: &'a ChatKey,
    ) -> Boxed<'a, Result<Option<Versioned<ChatMarks>>, StoreError>>;

    /// [`Actions::put_chat_marks`].
    fn put_chat_marks_boxed<'a>(
        &'a self,
        marks: &'a ChatMarks,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::rule_marks`].
    fn rule_marks_boxed<'a>(
        &'a self,
        key: &'a ChatKey,
    ) -> Boxed<'a, Result<Option<Versioned<RuleMarks>>, StoreError>>;

    /// [`Actions::put_rule_marks`].
    fn put_rule_marks_boxed<'a>(
        &'a self,
        marks: &'a RuleMarks,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::approve_token`].
    fn approve_token_boxed<'a>(
        &'a self,
        key: &'a ApproveTokenKey,
    ) -> Boxed<'a, Result<Option<Versioned<ApproveToken>>, StoreError>>;

    /// [`Actions::put_approve_token`].
    fn put_approve_token_boxed<'a>(
        &'a self,
        token: &'a ApproveToken,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Actions::forget_approve_token`].
    fn forget_approve_token_boxed<'a>(
        &'a self,
        key: &'a ApproveTokenKey,
    ) -> Boxed<'a, Result<(), StoreError>>;
}

impl<S: Store> DynActions for S {
    fn action_boxed<'a>(
        &'a self,
        key: &'a RunKey,
    ) -> Boxed<'a, Result<Option<Versioned<RerunRecord>>, StoreError>> {
        Box::pin(async move { self.actions().action(key).await })
    }

    fn put_action_boxed<'a>(
        &'a self,
        action: &'a RerunRecord,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_action(action, expected).await })
    }

    fn gesture_boxed<'a>(
        &'a self,
        key: &'a GestureKey,
    ) -> Boxed<'a, Result<Option<Versioned<GestureRecord>>, StoreError>> {
        Box::pin(async move { self.actions().gesture(key).await })
    }

    fn put_gesture_boxed<'a>(
        &'a self,
        gesture: &'a GestureRecord,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_gesture(gesture, expected).await })
    }

    fn left_record_boxed<'a>(
        &'a self,
        key: &'a LeftKey,
    ) -> Boxed<'a, Result<Option<Versioned<LeftRecord>>, StoreError>> {
        Box::pin(async move { self.actions().left_record(key).await })
    }

    fn put_left_record_boxed<'a>(
        &'a self,
        left: &'a LeftRecord,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_left_record(left, expected).await })
    }

    fn flight_boxed<'a>(
        &'a self,
        key: &'a FlightKey,
    ) -> Boxed<'a, Result<Option<Versioned<Flight>>, StoreError>> {
        Box::pin(async move { self.actions().flight(key).await })
    }

    fn put_flight_boxed<'a>(
        &'a self,
        flight: &'a Flight,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_flight(flight, expected).await })
    }

    fn offer_boxed<'a>(
        &'a self,
        id: &'a OfferId,
    ) -> Boxed<'a, Result<Option<Versioned<Offer>>, StoreError>> {
        Box::pin(async move { self.actions().offer(id).await })
    }

    fn put_offer_boxed<'a>(
        &'a self,
        offer: &'a Offer,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_offer(offer, expected).await })
    }

    fn snoozed_boxed<'a>(
        &'a self,
        key: &'a SnoozeKey,
    ) -> Boxed<'a, Result<Option<Versioned<Snoozed>>, StoreError>> {
        Box::pin(async move { self.actions().snoozed(key).await })
    }

    fn put_snoozed_boxed<'a>(
        &'a self,
        snoozed: &'a Snoozed,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_snoozed(snoozed, expected).await })
    }

    fn chat_marks_boxed<'a>(
        &'a self,
        key: &'a ChatKey,
    ) -> Boxed<'a, Result<Option<Versioned<ChatMarks>>, StoreError>> {
        Box::pin(async move { self.actions().chat_marks(key).await })
    }

    fn put_chat_marks_boxed<'a>(
        &'a self,
        marks: &'a ChatMarks,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_chat_marks(marks, expected).await })
    }

    fn rule_marks_boxed<'a>(
        &'a self,
        key: &'a ChatKey,
    ) -> Boxed<'a, Result<Option<Versioned<RuleMarks>>, StoreError>> {
        Box::pin(async move { self.actions().rule_marks(key).await })
    }

    fn put_rule_marks_boxed<'a>(
        &'a self,
        marks: &'a RuleMarks,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_rule_marks(marks, expected).await })
    }

    fn approve_token_boxed<'a>(
        &'a self,
        key: &'a ApproveTokenKey,
    ) -> Boxed<'a, Result<Option<Versioned<ApproveToken>>, StoreError>> {
        Box::pin(async move { self.actions().approve_token(key).await })
    }

    fn put_approve_token_boxed<'a>(
        &'a self,
        token: &'a ApproveToken,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.actions().put_approve_token(token, expected).await })
    }

    fn forget_approve_token_boxed<'a>(
        &'a self,
        key: &'a ApproveTokenKey,
    ) -> Boxed<'a, Result<(), StoreError>> {
        Box::pin(async move { self.actions().forget_approve_token(key).await })
    }
}

impl Actions for Erased<'_, dyn DynStore + '_> {
    async fn action(&self, key: &RunKey) -> Result<Option<Versioned<RerunRecord>>, StoreError> {
        self.0.action_boxed(key).await
    }

    async fn put_action(
        &self,
        action: &RerunRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_action_boxed(action, expected).await
    }

    async fn gesture(
        &self,
        key: &GestureKey,
    ) -> Result<Option<Versioned<GestureRecord>>, StoreError> {
        self.0.gesture_boxed(key).await
    }

    async fn put_gesture(
        &self,
        gesture: &GestureRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_gesture_boxed(gesture, expected).await
    }

    async fn left_record(
        &self,
        key: &LeftKey,
    ) -> Result<Option<Versioned<LeftRecord>>, StoreError> {
        self.0.left_record_boxed(key).await
    }

    async fn put_left_record(
        &self,
        left: &LeftRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_left_record_boxed(left, expected).await
    }

    async fn flight(&self, key: &FlightKey) -> Result<Option<Versioned<Flight>>, StoreError> {
        self.0.flight_boxed(key).await
    }

    async fn put_flight(
        &self,
        flight: &Flight,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_flight_boxed(flight, expected).await
    }

    async fn offer(&self, id: &OfferId) -> Result<Option<Versioned<Offer>>, StoreError> {
        self.0.offer_boxed(id).await
    }

    async fn put_offer(
        &self,
        offer: &Offer,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_offer_boxed(offer, expected).await
    }

    async fn snoozed(&self, key: &SnoozeKey) -> Result<Option<Versioned<Snoozed>>, StoreError> {
        self.0.snoozed_boxed(key).await
    }

    async fn put_snoozed(
        &self,
        snoozed: &Snoozed,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_snoozed_boxed(snoozed, expected).await
    }

    async fn chat_marks(&self, key: &ChatKey) -> Result<Option<Versioned<ChatMarks>>, StoreError> {
        self.0.chat_marks_boxed(key).await
    }

    async fn put_chat_marks(
        &self,
        marks: &ChatMarks,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_chat_marks_boxed(marks, expected).await
    }

    async fn rule_marks(&self, key: &ChatKey) -> Result<Option<Versioned<RuleMarks>>, StoreError> {
        self.0.rule_marks_boxed(key).await
    }

    async fn put_rule_marks(
        &self,
        marks: &RuleMarks,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_rule_marks_boxed(marks, expected).await
    }

    async fn approve_token(
        &self,
        key: &ApproveTokenKey,
    ) -> Result<Option<Versioned<ApproveToken>>, StoreError> {
        self.0.approve_token_boxed(key).await
    }

    async fn put_approve_token(
        &self,
        token: &ApproveToken,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_approve_token_boxed(token, expected).await
    }

    async fn forget_approve_token(&self, key: &ApproveTokenKey) -> Result<(), StoreError> {
        self.0.forget_approve_token_boxed(key).await
    }
}
