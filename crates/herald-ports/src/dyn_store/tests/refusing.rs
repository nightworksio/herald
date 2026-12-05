//! The actions of a store that refuses every call.

use super::{Refusing, refused};
use crate::{StoreError, Version, Versioned, Written};

impl crate::Actions for Refusing {
    async fn action(
        &self,
        _: &herald_core::RunKey,
    ) -> Result<Option<Versioned<herald_core::RerunRecord>>, StoreError> {
        Err(refused("action"))
    }

    async fn put_action(
        &self,
        _: &herald_core::RerunRecord,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_action"))
    }

    async fn gesture(
        &self,
        _: &herald_core::merging::GestureKey,
    ) -> Result<Option<Versioned<herald_core::merging::GestureRecord>>, StoreError> {
        Err(refused("gesture"))
    }

    async fn put_gesture(
        &self,
        _: &herald_core::merging::GestureRecord,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_gesture"))
    }

    async fn left_record(
        &self,
        _: &herald_core::merging::LeftKey,
    ) -> Result<Option<Versioned<herald_core::merging::LeftRecord>>, StoreError> {
        Err(refused("left_record"))
    }

    async fn put_left_record(
        &self,
        _: &herald_core::merging::LeftRecord,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_left_record"))
    }

    async fn flight(
        &self,
        _: &herald_core::merging::FlightKey,
    ) -> Result<Option<Versioned<herald_core::merging::Flight>>, StoreError> {
        Err(refused("flight"))
    }

    async fn put_flight(
        &self,
        _: &herald_core::merging::Flight,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_flight"))
    }

    async fn offer(
        &self,
        _: &herald_core::OfferId,
    ) -> Result<Option<Versioned<herald_core::Offer>>, StoreError> {
        Err(refused("offer"))
    }

    async fn put_offer(
        &self,
        _: &herald_core::Offer,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_offer"))
    }

    async fn snoozed(
        &self,
        _: &herald_core::SnoozeKey,
    ) -> Result<Option<Versioned<herald_core::Snoozed>>, StoreError> {
        Err(refused("snoozed"))
    }

    async fn put_snoozed(
        &self,
        _: &herald_core::Snoozed,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_snoozed"))
    }

    async fn chat_marks(
        &self,
        _: &herald_core::merging::ChatKey,
    ) -> Result<Option<Versioned<herald_core::merging::ChatMarks>>, StoreError> {
        Err(refused("chat_marks"))
    }

    async fn put_chat_marks(
        &self,
        _: &herald_core::merging::ChatMarks,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_chat_marks"))
    }

    async fn rule_marks(
        &self,
        _: &herald_core::merging::ChatKey,
    ) -> Result<Option<Versioned<herald_core::merging::RuleMarks>>, StoreError> {
        Err(refused("rule_marks"))
    }

    async fn put_rule_marks(
        &self,
        _: &herald_core::merging::RuleMarks,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_rule_marks"))
    }

    async fn approve_token(
        &self,
        _: &herald_core::ApproveTokenKey,
    ) -> Result<Option<Versioned<herald_core::ApproveToken>>, StoreError> {
        Err(refused("approve_token"))
    }

    async fn put_approve_token(
        &self,
        _: &herald_core::ApproveToken,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(refused("put_approve_token"))
    }

    async fn forget_approve_token(
        &self,
        _: &herald_core::ApproveTokenKey,
    ) -> Result<(), StoreError> {
        Err(refused("forget_approve_token"))
    }
}
