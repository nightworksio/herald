//! What herald did, one record per UTC day in one directory (ADR-0099).

use herald_core::ActivityDay;
use herald_ports::{Activity, StoreError, Version, Versioned, Written};

use super::RecordStore;
use crate::paths;
use crate::place::Place;
use crate::records::RecordBackend;

impl<R: RecordBackend> Activity for RecordStore<R> {
    async fn activity_day(&self, day: &str) -> Result<Option<Versioned<ActivityDay>>, StoreError> {
        self.listed(&paths::activity(day)).await
    }

    async fn put_activity_day(
        &self,
        day: &ActivityDay,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::activity(&day.day), day, expected)
            .await
    }

    async fn activity_days(&self) -> Result<Vec<ActivityDay>, StoreError> {
        let mut days = Vec::new();
        for place in self.places(&Place::directory(paths::ACTIVITY)).await? {
            if paths::activity_day(place.path()).is_some()
                && let Some(kept) = self.listed::<ActivityDay>(&place).await?
            {
                days.push(kept.value);
            }
        }
        Ok(days)
    }

    async fn expire_activity(&self, day: &str) -> Result<(), StoreError> {
        for place in self.places(&Place::directory(paths::ACTIVITY)).await? {
            if paths::activity_day(place.path()).is_some_and(|kept| kept < day) {
                self.removed(&place).await?;
            }
        }
        Ok(())
    }
}
