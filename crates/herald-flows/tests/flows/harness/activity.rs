use herald_core::ActivityDay;
use herald_ports::{Activity, StoreError, Version, Versioned, Written};

use super::{Failing, Fault, Refusing, broken};

impl Activity for Failing {
    async fn activity_day(&self, day: &str) -> Result<Option<Versioned<ActivityDay>>, StoreError> {
        self.inner.activity_day(day).await
    }

    async fn put_activity_day(
        &self,
        day: &ActivityDay,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        *self.activity_writes.lock().unwrap() += 1;
        match self.fault {
            Fault::WritesActivity => return Err(broken()),
            Fault::ActivityConflict => return Ok(Written::Conflict),
            _ => {}
        }
        self.inner.put_activity_day(day, expected).await
    }

    async fn activity_days(&self) -> Result<Vec<ActivityDay>, StoreError> {
        if self.fault == Fault::ReadsActivity {
            return Err(broken());
        }
        self.inner.activity_days().await
    }

    async fn expire_activity(&self, day: &str) -> Result<(), StoreError> {
        if self.fault == Fault::ExpiresActivity {
            return Err(broken());
        }
        self.inner.expire_activity(day).await
    }
}

impl Activity for Refusing {
    async fn activity_day(&self, _: &str) -> Result<Option<Versioned<ActivityDay>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_activity_day(
        &self,
        _: &ActivityDay,
        _: Option<Version>,
    ) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }

    async fn activity_days(&self) -> Result<Vec<ActivityDay>, StoreError> {
        Err(self.0.clone())
    }

    async fn expire_activity(&self, _: &str) -> Result<(), StoreError> {
        Err(self.0.clone())
    }
}
