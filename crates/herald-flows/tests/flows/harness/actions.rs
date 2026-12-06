use herald_core::merging::{
    ChatKey, ChatMarks, Flight, FlightKey, GestureKey, GestureRecord, HandedOff, LeftKey,
    LeftRecord, RuleMarks, Stepped, TakenOut,
};
use herald_core::{
    ApproveToken, ApproveTokenKey, Offer, OfferId, Reran, RerunRecord, RunKey, SnoozeKey, Snoozed,
};
use herald_ports::{Actions, StoreError, Version, Versioned, Written};

use super::{Failing, Fault, Refusing, broken};

impl Actions for Failing {
    async fn action(&self, key: &RunKey) -> Result<Option<Versioned<RerunRecord>>, StoreError> {
        if self.fault == Fault::ReadsActions {
            return Err(broken());
        }
        self.inner.action(key).await
    }

    async fn put_action(
        &self,
        action: &RerunRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesActions => Err(broken()),
            Fault::ActionsConflict => Ok(Written::Conflict),
            Fault::SettlesNoAction if action.outcome != Reran::Calling => Err(broken()),
            _ => self.inner.put_action(action, expected).await,
        }
    }

    async fn gesture(
        &self,
        key: &GestureKey,
    ) -> Result<Option<Versioned<GestureRecord>>, StoreError> {
        if self.fault == Fault::ReadsActions {
            return Err(broken());
        }
        self.inner.gesture(key).await
    }

    async fn put_gesture(
        &self,
        gesture: &GestureRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let settled = gesture.taken_out.last().map_or_else(
            || {
                gesture
                    .hand_off
                    .as_ref()
                    .is_some_and(|hand_off| hand_off.outcome != HandedOff::Calling)
                    || gesture
                        .own
                        .steps
                        .last()
                        .is_some_and(|step| step.outcome != Stepped::Calling)
            },
            |out| out.outcome != TakenOut::Calling,
        );
        match self.fault {
            Fault::WritesActions => Err(broken()),
            Fault::ActionsConflict => Ok(Written::Conflict),
            Fault::SettlesNoAction if settled => Err(broken()),
            _ => self.inner.put_gesture(gesture, expected).await,
        }
    }

    async fn left_record(
        &self,
        key: &LeftKey,
    ) -> Result<Option<Versioned<LeftRecord>>, StoreError> {
        if matches!(self.fault, Fault::ReadsActions | Fault::ReadsLeft) {
            return Err(broken());
        }
        self.inner.left_record(key).await
    }

    async fn put_left_record(
        &self,
        left: &LeftRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesActions | Fault::WritesLeft => Err(broken()),
            _ => self.inner.put_left_record(left, expected).await,
        }
    }

    async fn flight(&self, key: &FlightKey) -> Result<Option<Versioned<Flight>>, StoreError> {
        if matches!(self.fault, Fault::ReadsActions | Fault::ReadsFlight) {
            return Err(broken());
        }
        self.inner.flight(key).await
    }

    async fn put_flight(
        &self,
        flight: &Flight,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesActions => Err(broken()),
            Fault::ActionsConflict | Fault::FlightConflicts => Ok(Written::Conflict),
            _ => self.inner.put_flight(flight, expected).await,
        }
    }

    async fn offer(&self, id: &OfferId) -> Result<Option<Versioned<Offer>>, StoreError> {
        if self.fault == Fault::ReadsActions {
            return Err(broken());
        }
        self.inner.offer(id).await
    }

    async fn put_offer(
        &self,
        offer: &Offer,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesActions => Err(broken()),
            Fault::ActionsConflict => Ok(Written::Conflict),
            _ => self.inner.put_offer(offer, expected).await,
        }
    }

    async fn snoozed(&self, key: &SnoozeKey) -> Result<Option<Versioned<Snoozed>>, StoreError> {
        if matches!(self.fault, Fault::ReadsActions | Fault::ReadsSnoozes) {
            return Err(broken());
        }
        self.inner.snoozed(key).await
    }

    async fn put_snoozed(
        &self,
        snoozed: &Snoozed,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesActions | Fault::WritesSnoozes => Err(broken()),
            Fault::ActionsConflict | Fault::SnoozesConflict => Ok(Written::Conflict),
            _ => self.inner.put_snoozed(snoozed, expected).await,
        }
    }

    async fn chat_marks(&self, key: &ChatKey) -> Result<Option<Versioned<ChatMarks>>, StoreError> {
        if matches!(self.fault, Fault::ReadsActions | Fault::ReadsChats) {
            return Err(broken());
        }
        self.inner.chat_marks(key).await
    }

    async fn put_chat_marks(
        &self,
        marks: &ChatMarks,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesActions | Fault::WritesChats => Err(broken()),
            Fault::ActionsConflict | Fault::ChatsConflict => Ok(Written::Conflict),
            _ => self.inner.put_chat_marks(marks, expected).await,
        }
    }

    async fn rule_marks(&self, key: &ChatKey) -> Result<Option<Versioned<RuleMarks>>, StoreError> {
        if matches!(self.fault, Fault::ReadsActions | Fault::ReadsRules)
            || (self.fault == Fault::ReadsRulesOnce && !self.read_once())
        {
            return Err(broken());
        }
        self.inner.rule_marks(key).await
    }

    async fn put_rule_marks(
        &self,
        marks: &RuleMarks,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesActions | Fault::WritesRules => Err(broken()),
            Fault::ActionsConflict | Fault::RulesConflict => Ok(Written::Conflict),
            _ => self.inner.put_rule_marks(marks, expected).await,
        }
    }

    async fn approve_token(
        &self,
        key: &ApproveTokenKey,
    ) -> Result<Option<Versioned<ApproveToken>>, StoreError> {
        if matches!(self.fault, Fault::ReadsActions | Fault::ReadsApproveTokens) {
            return Err(broken());
        }
        self.inner.approve_token(key).await
    }

    async fn put_approve_token(
        &self,
        token: &ApproveToken,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesActions | Fault::WritesApproveTokens => Err(broken()),
            Fault::ActionsConflict | Fault::ApproveTokensConflict => Ok(Written::Conflict),
            _ => self.inner.put_approve_token(token, expected).await,
        }
    }

    async fn forget_approve_token(&self, key: &ApproveTokenKey) -> Result<(), StoreError> {
        if matches!(
            self.fault,
            Fault::WritesActions | Fault::WritesApproveTokens
        ) {
            return Err(broken());
        }
        self.inner.forget_approve_token(key).await
    }
}

impl Actions for Refusing {
    async fn action(&self, _: &RunKey) -> Result<Option<Versioned<RerunRecord>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_action(&self, _: &RerunRecord, _: Option<Version>) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn gesture(
        &self,
        _: &GestureKey,
    ) -> Result<Option<Versioned<GestureRecord>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_gesture(
        &self,
        _: &GestureRecord,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn left_record(&self, _: &LeftKey) -> Result<Option<Versioned<LeftRecord>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_left_record(
        &self,
        _: &LeftRecord,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn flight(&self, _: &FlightKey) -> Result<Option<Versioned<Flight>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_flight(&self, _: &Flight, _: Option<Version>) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn offer(&self, _: &OfferId) -> Result<Option<Versioned<Offer>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_offer(&self, _: &Offer, _: Option<Version>) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn snoozed(&self, _: &SnoozeKey) -> Result<Option<Versioned<Snoozed>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_snoozed(&self, _: &Snoozed, _: Option<Version>) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn chat_marks(&self, _: &ChatKey) -> Result<Option<Versioned<ChatMarks>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_chat_marks(
        &self,
        _: &ChatMarks,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn rule_marks(&self, _: &ChatKey) -> Result<Option<Versioned<RuleMarks>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_rule_marks(
        &self,
        _: &RuleMarks,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn approve_token(
        &self,
        _: &ApproveTokenKey,
    ) -> Result<Option<Versioned<ApproveToken>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_approve_token(
        &self,
        _: &ApproveToken,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn forget_approve_token(&self, _: &ApproveTokenKey) -> Result<(), StoreError> {
        Err(self.0.clone())
    }
}
