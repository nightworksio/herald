use herald_core::merging::{
    ChatKey, ChatMarks, Flight, FlightKey, GestureKey, GestureRecord, LeftKey, LeftRecord,
    RuleMarks,
};
use herald_core::{
    ApproveToken, ApproveTokenKey, Offer, OfferId, Reran, RerunRecord, RunKey, SnoozeKey, Snoozed,
};
use herald_ports::{Actions, StoreError, Version, Versioned, Written};

use super::{Fault, Faulty, refused};
use crate::conformance::actions::{action, chatting, gestured, offered, run, snoozing, tokened};

impl Actions for Faulty {
    async fn action(&self, key: &RunKey) -> Result<Option<Versioned<RerunRecord>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesActionsAcrossHeads => run(&key.run, &key.job, "abc"),
            Fault::SharesActionsAcrossJobs => run(&key.run, "70", &key.head),
            _ => key.clone(),
        };
        let read = self.inner.action(&asked).await?;
        if self.fault == Fault::HoldsAnUnwrittenAction && read.is_none() {
            return Ok(Some(Versioned {
                value: action(key.clone(), Reran::Rerun),
                version: Version(1),
            }));
        }
        Ok(read)
    }

    async fn put_action(
        &self,
        action: &RerunRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.action(&action.key).await?;
        match self.fault {
            Fault::OverwritesAnyActionVersion if expected.is_none() => {
                let version = current.map(|current| current.version);
                self.inner.put_action(action, version).await
            }
            Fault::OverwritesAStaleActionVersion if expected.is_some() => {
                let version = current.map(|current| current.version);
                self.inner.put_action(action, version).await
            }
            Fault::KeepsTheFirstAction if expected.is_some() => match current {
                Some(current) => self.inner.put_action(&current.value, expected).await,
                None => self.inner.put_action(action, expected).await,
            },
            _ => self.inner.put_action(action, expected).await,
        }
    }

    async fn gesture(
        &self,
        key: &GestureKey,
    ) -> Result<Option<Versioned<GestureRecord>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesGesturesAcrossKeys => gestured(0),
            _ => key.clone(),
        };
        self.inner.gesture(&asked).await
    }

    async fn put_gesture(
        &self,
        gesture: &GestureRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        match self.fault {
            Fault::OverwritesAnyGestureVersion if expected.is_none() => {
                let current = self.inner.gesture(&gesture.key).await?;
                let version = current.map(|current| current.version);
                self.inner.put_gesture(gesture, version).await
            }
            _ => self.inner.put_gesture(gesture, expected).await,
        }
    }

    async fn left_record(
        &self,
        key: &LeftKey,
    ) -> Result<Option<Versioned<LeftRecord>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesLeftAcrossPulls => LeftKey {
                number: 7,
                ..key.clone()
            },
            _ => key.clone(),
        };
        self.inner.left_record(&asked).await
    }

    async fn put_left_record(
        &self,
        left: &LeftRecord,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        match self.fault {
            Fault::OverwritesAnyLeftVersion => {
                let current = self.inner.left_record(&left.key).await?;
                let version = current.map(|current| current.version);
                self.inner.put_left_record(left, version).await
            }
            _ => self.inner.put_left_record(left, expected).await,
        }
    }

    async fn flight(&self, key: &FlightKey) -> Result<Option<Versioned<Flight>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesFlightsAcrossBranches => FlightKey {
                branch: "main".to_owned(),
                ..key.clone()
            },
            _ => key.clone(),
        };
        self.inner.flight(&asked).await
    }

    async fn put_flight(
        &self,
        flight: &Flight,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.flight(&flight.key).await?;
        let version = current.map(|current| current.version);
        match self.fault {
            Fault::OverwritesAnyFlightVersion if expected.is_none() => {
                self.inner.put_flight(flight, version).await
            }
            Fault::OverwritesAStaleFlightVersion if expected.is_some() => {
                self.inner.put_flight(flight, version).await
            }
            _ => self.inner.put_flight(flight, expected).await,
        }
    }

    async fn offer(&self, id: &OfferId) -> Result<Option<Versioned<Offer>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesOffersAcrossIds => offered(1, "1").id,
            _ => id.clone(),
        };
        self.inner.offer(&asked).await
    }

    async fn put_offer(
        &self,
        offer: &Offer,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.offer(&offer.id).await?;
        let version = current.map(|current| current.version);
        match self.fault {
            Fault::OverwritesAnyOfferVersion if expected.is_none() => {
                self.inner.put_offer(offer, version).await
            }
            Fault::OverwritesAStaleOfferVersion if expected.is_some() => {
                self.inner.put_offer(offer, version).await
            }
            _ => self.inner.put_offer(offer, expected).await,
        }
    }

    async fn snoozed(&self, key: &SnoozeKey) -> Result<Option<Versioned<Snoozed>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesSnoozesAcrossPulls => snoozing(7),
            _ => key.clone(),
        };
        self.inner.snoozed(&asked).await
    }

    async fn put_snoozed(
        &self,
        snoozed: &Snoozed,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.snoozed(&snoozed.key).await?;
        let version = current.as_ref().map(|current| current.version);
        match self.fault {
            Fault::OverwritesAnySnoozeVersion if expected.is_none() => {
                self.inner.put_snoozed(snoozed, version).await
            }
            Fault::OverwritesAStaleSnoozeVersion if expected.is_some() => {
                self.inner.put_snoozed(snoozed, version).await
            }
            Fault::KeepsTheFirstSnooze if expected.is_some() => match current {
                Some(current) => self.inner.put_snoozed(&current.value, expected).await,
                None => self.inner.put_snoozed(snoozed, expected).await,
            },
            _ => self.inner.put_snoozed(snoozed, expected).await,
        }
    }

    async fn chat_marks(&self, key: &ChatKey) -> Result<Option<Versioned<ChatMarks>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesChatsAcrossRepositories => chatting("o/r"),
            _ => key.clone(),
        };
        self.inner.chat_marks(&asked).await
    }

    async fn put_chat_marks(
        &self,
        marks: &ChatMarks,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.chat_marks(&marks.key).await?;
        let version = current.as_ref().map(|current| current.version);
        match self.fault {
            Fault::OverwritesAnyChatVersion if expected.is_none() => {
                self.inner.put_chat_marks(marks, version).await
            }
            Fault::OverwritesAStaleChatVersion if expected.is_some() => {
                self.inner.put_chat_marks(marks, version).await
            }
            Fault::KeepsTheFirstChats if expected.is_some() => match current {
                Some(current) => self.inner.put_chat_marks(&current.value, expected).await,
                None => self.inner.put_chat_marks(marks, expected).await,
            },
            _ => self.inner.put_chat_marks(marks, expected).await,
        }
    }

    async fn rule_marks(&self, key: &ChatKey) -> Result<Option<Versioned<RuleMarks>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesRulesAcrossRepositories => chatting("o/r"),
            _ => key.clone(),
        };
        self.inner.rule_marks(&asked).await
    }

    async fn put_rule_marks(
        &self,
        marks: &RuleMarks,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.rule_marks(&marks.key).await?;
        let version = current.as_ref().map(|current| current.version);
        match self.fault {
            Fault::OverwritesAnyRuleVersion if expected.is_none() => {
                self.inner.put_rule_marks(marks, version).await
            }
            Fault::OverwritesAStaleRuleVersion if expected.is_some() => {
                self.inner.put_rule_marks(marks, version).await
            }
            Fault::KeepsTheFirstRules if expected.is_some() => match current {
                Some(current) => self.inner.put_rule_marks(&current.value, expected).await,
                None => self.inner.put_rule_marks(marks, expected).await,
            },
            _ => self.inner.put_rule_marks(marks, expected).await,
        }
    }

    async fn approve_token(
        &self,
        key: &ApproveTokenKey,
    ) -> Result<Option<Versioned<ApproveToken>>, StoreError> {
        self.refuses()?;
        let asked = match self.fault {
            Fault::SharesApproveTokensAcrossPeople => tokened("ada"),
            _ => key.clone(),
        };
        self.inner.approve_token(&asked).await
    }

    async fn put_approve_token(
        &self,
        token: &ApproveToken,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.approve_token(&token.key).await?;
        let version = current.as_ref().map(|current| current.version);
        match self.fault {
            Fault::OverwritesAnyApproveTokenVersion if expected.is_none() => {
                self.inner.put_approve_token(token, version).await
            }
            Fault::OverwritesAStaleApproveTokenVersion if expected.is_some() => {
                self.inner.put_approve_token(token, version).await
            }
            Fault::KeepsTheFirstApproveToken if expected.is_some() => match current {
                Some(current) => self.inner.put_approve_token(&current.value, expected).await,
                None => self.inner.put_approve_token(token, expected).await,
            },
            _ => self.inner.put_approve_token(token, expected).await,
        }
    }

    async fn forget_approve_token(&self, key: &ApproveTokenKey) -> Result<(), StoreError> {
        self.refuses()?;
        if self.fault == Fault::KeepsAForgottenApproveToken {
            return Ok(());
        }
        self.inner.forget_approve_token(key).await
    }
}

#[test]
fn a_store_that_breaks_its_promises_on_the_record_of_a_re_run_is_refused() {
    refused(&[
        (
            Fault::HoldsAnUnwrittenAction,
            "a new store holds the record of a re-run",
        ),
        (
            Fault::OverwritesAnyActionVersion,
            "the record of a re-run was written as new over one that exists",
        ),
        (
            Fault::OverwritesAStaleActionVersion,
            "the record of a re-run was written over a stale version",
        ),
        (
            Fault::KeepsTheFirstAction,
            "the record of a re-run did not read back as last written",
        ),
        (
            Fault::SharesActionsAcrossHeads,
            "the record of a re-run on one head was read for another",
        ),
        (
            Fault::SharesActionsAcrossJobs,
            "the record of a re-run of one job was read for another",
        ),
    ]);
}

#[test]
fn a_store_that_breaks_its_promises_on_the_record_of_a_gesture_is_refused() {
    refused(&[
        (
            Fault::OverwritesAnyGestureVersion,
            "the record of a gesture was written as new over one that exists",
        ),
        (
            Fault::SharesGesturesAcrossKeys,
            "the record of one gesture was read for another id",
        ),
    ]);
}

#[test]
fn a_store_that_breaks_its_promises_on_the_record_of_a_leaving_is_refused() {
    refused(&[
        (
            Fault::OverwritesAnyLeftVersion,
            "the record of a pull request leaving herald's queue was written as new over one that exists",
        ),
        (
            Fault::SharesLeftAcrossPulls,
            "the record of one pull request leaving herald's queue was read for another",
        ),
    ]);
}

#[test]
fn a_store_that_breaks_its_promises_on_the_record_of_a_flight_is_refused() {
    refused(&[
        (
            Fault::OverwritesAnyFlightVersion,
            "the record of a pull request in flight was written as new over one that exists",
        ),
        (
            Fault::OverwritesAStaleFlightVersion,
            "the record of a pull request in flight was written over a stale version",
        ),
        (
            Fault::SharesFlightsAcrossBranches,
            "the record of the pull request in flight on one branch was read for another",
        ),
    ]);
}

#[test]
fn a_store_that_breaks_its_promises_on_an_offer_is_refused() {
    refused(&[
        (
            Fault::OverwritesAnyOfferVersion,
            "an offer was written as new over one that exists",
        ),
        (
            Fault::OverwritesAStaleOfferVersion,
            "an offer was written over a stale version",
        ),
        (
            Fault::SharesOffersAcrossIds,
            "one offer was read for another id",
        ),
    ]);
}

#[test]
fn a_store_that_breaks_its_promises_on_a_snooze_is_refused() {
    refused(&[
        (
            Fault::OverwritesAnySnoozeVersion,
            "a snooze was written as new over one that exists",
        ),
        (
            Fault::OverwritesAStaleSnoozeVersion,
            "a snooze was written over a stale version",
        ),
        (
            Fault::KeepsTheFirstSnooze,
            "a snooze did not read back as last written",
        ),
        (
            Fault::SharesSnoozesAcrossPulls,
            "the snooze of one pull request was read for another",
        ),
    ]);
}

#[test]
fn a_store_that_breaks_its_promises_on_chat_gestures_is_refused() {
    refused(&[
        (
            Fault::OverwritesAnyChatVersion,
            "chat gestures were written as new over those that exist",
        ),
        (
            Fault::OverwritesAStaleChatVersion,
            "chat gestures were written over a stale version",
        ),
        (
            Fault::KeepsTheFirstChats,
            "chat gestures did not read back as last written",
        ),
        (
            Fault::SharesChatsAcrossRepositories,
            "the chat gestures of one repository were read for another",
        ),
    ]);
}

#[test]
fn a_store_that_breaks_its_promises_on_rule_entries_is_refused() {
    refused(&[
        (
            Fault::OverwritesAnyRuleVersion,
            "rule entries were written as new over those that exist",
        ),
        (
            Fault::OverwritesAStaleRuleVersion,
            "rule entries were written over a stale version",
        ),
        (
            Fault::KeepsTheFirstRules,
            "rule entries did not read back as last written",
        ),
        (
            Fault::SharesRulesAcrossRepositories,
            "the rule entries of one repository were read for another",
        ),
    ]);
}

#[test]
fn a_store_that_breaks_its_promises_on_an_approve_token_is_refused() {
    refused(&[
        (
            Fault::OverwritesAnyApproveTokenVersion,
            "an Approve token was written as new over one that exists",
        ),
        (
            Fault::OverwritesAStaleApproveTokenVersion,
            "an Approve token was written over a stale version",
        ),
        (
            Fault::KeepsTheFirstApproveToken,
            "an Approve token did not read back as last written",
        ),
        (
            Fault::SharesApproveTokensAcrossPeople,
            "one person's Approve token was read for another",
        ),
        (
            Fault::KeepsAForgottenApproveToken,
            "a forgotten Approve token was still read",
        ),
    ]);
}
