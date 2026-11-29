//! What herald did with each event, each press and each inbound request
//! it refused, one record per UTC day (ADR-0099).

use std::future::{Future, ready};

use herald_core::ActivityDay;

use super::{Held, StoreError, Unkept, Version, Versioned, Written};

/// One record per UTC day of what herald did, written with
/// compare-and-set, and forgotten once older than the config keeps it
/// (ADR-0099).
pub trait Activity: Sync {
    /// What herald did on `day`, `YYYY-MM-DD`, where it kept anything.
    fn activity_day(
        &self,
        day: &str,
    ) -> impl Future<Output = Result<Option<Versioned<ActivityDay>>, StoreError>> + Send;

    /// Writes `day` if its stored record is at `expected`, or absent when
    /// `expected` is `None`.
    fn put_activity_day(
        &self,
        day: &ActivityDay,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;

    /// Every day kept, in no order.
    fn activity_days(&self) -> impl Future<Output = Result<Vec<ActivityDay>, StoreError>> + Send;

    /// Forgets every day before `day`.
    fn expire_activity(&self, day: &str) -> impl Future<Output = Result<(), StoreError>> + Send;
}

impl Activity for Unkept {
    fn activity_day(
        &self,
        _: &str,
    ) -> impl Future<Output = Result<Option<Versioned<ActivityDay>>, StoreError>> + Send {
        ready(Err(Held::Activity.unsupported()))
    }

    fn put_activity_day(
        &self,
        _: &ActivityDay,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::Activity.unsupported()))
    }

    fn activity_days(&self) -> impl Future<Output = Result<Vec<ActivityDay>, StoreError>> + Send {
        ready(Err(Held::Activity.unsupported()))
    }

    fn expire_activity(&self, _: &str) -> impl Future<Output = Result<(), StoreError>> + Send {
        ready(Err(Held::Activity.unsupported()))
    }
}
