use herald_core::{ActivityDay, Happening};
use herald_ports::{Activity, StoreError, Version, Versioned, Written};

use super::{Fault, Faulty, refused};

impl Activity for Faulty {
    async fn activity_day(&self, day: &str) -> Result<Option<Versioned<ActivityDay>>, StoreError> {
        self.refuses()?;
        let read = self.inner.activity_day(day).await?;
        Ok(match self.fault {
            Fault::KeepsAnUnwrittenDay if read.is_none() => Some(Versioned {
                value: ActivityDay::default(),
                version: Version(1),
            }),
            Fault::ReadsTheFirstDay => read.map(|mut read| {
                read.value.more = 0;
                read
            }),
            _ => read,
        })
    }

    async fn put_activity_day(
        &self,
        day: &ActivityDay,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.activity_day(&day.day).await?;
        match self.fault {
            Fault::OverwritesAnyDayVersion => {
                let version = current.map(|current| current.version);
                self.inner.put_activity_day(day, version).await
            }
            Fault::OverwritesAStaleDayVersion if expected.is_some() => {
                let version = current.map(|current| current.version);
                self.inner.put_activity_day(day, version).await
            }
            Fault::KeepsNoEntries => {
                let kept = ActivityDay {
                    entries: Vec::new(),
                    ..day.clone()
                };
                self.inner.put_activity_day(&kept, expected).await
            }
            Fault::ForgetsOrigins => {
                let mut kept = day.clone();
                for entry in &mut kept.entries {
                    if let Happening::Event { origin, .. } = &mut entry.did {
                        *origin = None;
                    }
                }
                self.inner.put_activity_day(&kept, expected).await
            }
            _ => self.inner.put_activity_day(day, expected).await,
        }
    }

    async fn activity_days(&self) -> Result<Vec<ActivityDay>, StoreError> {
        self.refuses()?;
        let mut days = self.inner.activity_days().await?;
        if self.fault == Fault::ListsNoEarlierDay {
            days.retain(|day| day.day.as_str() >= "2027-01-02");
        }
        Ok(days)
    }

    async fn expire_activity(&self, day: &str) -> Result<(), StoreError> {
        self.refuses()?;
        match self.fault {
            Fault::ExpiresEveryDay => self.inner.expire_activity("9999-12-31").await,
            _ => self.inner.expire_activity(day).await,
        }
    }
}

#[test]
fn a_store_that_breaks_its_promises_on_activity_is_refused() {
    refused(&[
        (
            Fault::KeepsAnUnwrittenDay,
            "a new store keeps a day of activity",
        ),
        (
            Fault::OverwritesAnyDayVersion,
            "a day of activity was written over a version it did not expect",
        ),
        (
            Fault::OverwritesAStaleDayVersion,
            "a day of activity was written over a version it did not expect",
        ),
        (
            Fault::KeepsNoEntries,
            "a day of activity read back was not the one written last",
        ),
        (
            Fault::ForgetsOrigins,
            "a day of activity read back was not the one written last",
        ),
        (
            Fault::ReadsTheFirstDay,
            "a day of activity read back was not the one written last",
        ),
        (
            Fault::ListsNoEarlierDay,
            "the days of activity were not listed as written",
        ),
        (
            Fault::ExpiresEveryDay,
            "a day of activity before the day expired was kept, or one from it forgotten",
        ),
    ]);
}
