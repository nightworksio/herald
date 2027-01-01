use super::long::is_long;
use super::*;

impl Announcements for Faulty {
    async fn latest(&self, project: &str) -> Result<Option<Versioned<Latest>>, StoreError> {
        self.refuses()?;
        self.inner.latest(project).await
    }

    async fn every_latest(&self) -> Result<Vec<Latest>, StoreError> {
        self.refuses()?;
        if self.fault == Fault::ListsNoLatest {
            return Ok(Vec::new());
        }
        if self.fault == Fault::ListsAnUnwrittenLatest {
            return Ok(vec![announced("unwritten", "0.1.0")]);
        }
        let mut every = self.inner.every_latest().await?;
        if self.fault == Fault::ListsLongLatestTwice {
            let long = every.iter().filter(|latest| is_long(&latest.project));
            every.extend(long.cloned().collect::<Vec<_>>());
        }
        Ok(every)
    }

    async fn put_latest(
        &self,
        latest: &Latest,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let expected = match self.fault {
            Fault::OverwritesLatest => self
                .inner
                .latest(&latest.project)
                .await?
                .map(|kept| kept.version),
            _ => expected,
        };
        let written = self.inner.put_latest(latest, expected).await?;
        Ok(self.raced(Fault::RacesLatest, latest.project == "raced", written))
    }

    async fn forget_latest(&self, project: &str) -> Result<(), StoreError> {
        self.refuses()?;
        match self.fault {
            Fault::KeepsForgottenLatest => Ok(()),
            Fault::KeepsForgottenLongLatest if is_long(project) => Ok(()),
            Fault::ForgetsEveryLongLatest if !is_long(project) => {
                self.inner.forget_latest(project).await
            }
            Fault::ForgetsEveryLatest | Fault::ForgetsEveryLongLatest => {
                for latest in self.inner.every_latest().await? {
                    self.inner.forget_latest(&latest.project).await?;
                }
                Ok(())
            }
            _ => self.inner.forget_latest(project).await,
        }
    }
}
