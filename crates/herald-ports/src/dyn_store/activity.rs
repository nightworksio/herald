//! What herald did, by day, read and written through an erased store
//! (ADR-0099).

use herald_core::ActivityDay;

use super::DynStore;
use crate::erased::{Boxed, Erased};
use crate::store::{Activity, Store, StoreError, Version, Versioned, Written};

/// [`Activity`], boxed so a store object answers it.
pub trait DynActivity: Sync {
    /// [`Activity::activity_day`].
    fn activity_day_boxed<'a>(
        &'a self,
        day: &'a str,
    ) -> Boxed<'a, Result<Option<Versioned<ActivityDay>>, StoreError>>;

    /// [`Activity::put_activity_day`].
    fn put_activity_day_boxed<'a>(
        &'a self,
        day: &'a ActivityDay,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;

    /// [`Activity::activity_days`].
    fn activity_days_boxed(&self) -> Boxed<'_, Result<Vec<ActivityDay>, StoreError>>;

    /// [`Activity::expire_activity`].
    fn expire_activity_boxed<'a>(&'a self, day: &'a str) -> Boxed<'a, Result<(), StoreError>>;
}

impl<S: Store> DynActivity for S {
    fn activity_day_boxed<'a>(
        &'a self,
        day: &'a str,
    ) -> Boxed<'a, Result<Option<Versioned<ActivityDay>>, StoreError>> {
        Box::pin(async move { self.activity().activity_day(day).await })
    }

    fn put_activity_day_boxed<'a>(
        &'a self,
        day: &'a ActivityDay,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.activity().put_activity_day(day, expected).await })
    }

    fn activity_days_boxed(&self) -> Boxed<'_, Result<Vec<ActivityDay>, StoreError>> {
        Box::pin(async move { self.activity().activity_days().await })
    }

    fn expire_activity_boxed<'a>(&'a self, day: &'a str) -> Boxed<'a, Result<(), StoreError>> {
        Box::pin(async move { self.activity().expire_activity(day).await })
    }
}

impl Activity for Erased<'_, dyn DynStore + '_> {
    async fn activity_day(&self, day: &str) -> Result<Option<Versioned<ActivityDay>>, StoreError> {
        self.0.activity_day_boxed(day).await
    }

    async fn put_activity_day(
        &self,
        day: &ActivityDay,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_activity_day_boxed(day, expected).await
    }

    async fn activity_days(&self) -> Result<Vec<ActivityDay>, StoreError> {
        self.0.activity_days_boxed().await
    }

    async fn expire_activity(&self, day: &str) -> Result<(), StoreError> {
        self.0.expire_activity_boxed(day).await
    }
}
