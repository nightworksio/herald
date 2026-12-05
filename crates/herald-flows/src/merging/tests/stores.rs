//! The store a queue's judging is tested against: one whose records cannot
//! be read, one whose writes all conflict, or one a dry run must never
//! write to; each keeping no rule entry.

use herald_core::merging::{Flight, FlightKey, GestureKey, GestureRecord, LeftKey, LeftRecord};
use herald_core::{Offer, OfferId, RerunRecord, RunKey};
use herald_ports::{Actions, StoreError, Version, Versioned, Written};

/// How a judged queue's store answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::merging) enum Judging {
    /// Every read of a gesture fails, and every write conflicts.
    Down,
    /// No gesture is kept, and every write conflicts.
    Conflicting,
    /// No gesture is kept, and a write is a test's failure.
    ReadOnly,
}

impl Actions for Judging {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn action(&self, _: &RunKey) -> Result<Option<Versioned<RerunRecord>>, StoreError> {
        unreachable!("a queue reads no re-run")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_action(&self, _: &RerunRecord, _: Option<Version>) -> Result<Written, StoreError> {
        unreachable!("a queue writes no re-run")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn gesture(
        &self,
        _: &GestureKey,
    ) -> Result<Option<Versioned<GestureRecord>>, StoreError> {
        if *self == Self::Down {
            return Err(StoreError::Unavailable {
                reason: "down".to_owned(),
            });
        }
        Ok(None)
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_gesture(
        &self,
        _: &GestureRecord,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        assert_ne!(*self, Self::ReadOnly, "a dry run writes no record");
        Ok(Written::Conflict)
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn left_record(&self, _: &LeftKey) -> Result<Option<Versioned<LeftRecord>>, StoreError> {
        unreachable!("judging a queue reads no leaving")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_left_record(
        &self,
        _: &LeftRecord,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        unreachable!("judging a queue writes no leaving")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn flight(&self, _: &FlightKey) -> Result<Option<Versioned<Flight>>, StoreError> {
        unreachable!("judging a queue reads no flight")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_flight(&self, _: &Flight, _: Option<Version>) -> Result<Written, StoreError> {
        unreachable!("judging a queue writes no flight")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn offer(&self, _: &OfferId) -> Result<Option<Versioned<Offer>>, StoreError> {
        unreachable!("judging a queue reads no offer")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_offer(&self, _: &Offer, _: Option<Version>) -> Result<Written, StoreError> {
        unreachable!("judging a queue writes no offer")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn snoozed(
        &self,
        _: &herald_core::SnoozeKey,
    ) -> Result<Option<Versioned<herald_core::Snoozed>>, StoreError> {
        unreachable!("judging a queue reads no snooze")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_snoozed(
        &self,
        _: &herald_core::Snoozed,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        unreachable!("judging a queue writes no snooze")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn chat_marks(
        &self,
        _: &herald_core::merging::ChatKey,
    ) -> Result<Option<Versioned<herald_core::merging::ChatMarks>>, StoreError> {
        unreachable!("judging a queue whose gesture is the forge's reads no chat gesture")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_chat_marks(
        &self,
        _: &herald_core::merging::ChatMarks,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        unreachable!("judging a queue writes no chat gesture")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn rule_marks(
        &self,
        _: &herald_core::merging::ChatKey,
    ) -> Result<Option<Versioned<herald_core::merging::RuleMarks>>, StoreError> {
        if *self == Self::Down {
            return Err(StoreError::Unavailable {
                reason: "down".to_owned(),
            });
        }
        Ok(None)
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_rule_marks(
        &self,
        _: &herald_core::merging::RuleMarks,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        assert_ne!(*self, Self::ReadOnly, "a dry run writes no rule entry");
        Ok(Written::Conflict)
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn approve_token(
        &self,
        _: &herald_core::ApproveTokenKey,
    ) -> Result<Option<Versioned<herald_core::ApproveToken>>, StoreError> {
        unreachable!("judging a queue reads no Approve token")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn put_approve_token(
        &self,
        _: &herald_core::ApproveToken,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        unreachable!("judging a queue writes no Approve token")
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]
    async fn forget_approve_token(
        &self,
        _: &herald_core::ApproveTokenKey,
    ) -> Result<(), StoreError> {
        unreachable!("judging a queue forgets no Approve token")
    }
}
