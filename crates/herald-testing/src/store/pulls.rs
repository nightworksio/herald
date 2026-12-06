//! The pull requests, code owners, bases and reconciliations
//! [`FakeStore`] keeps.

use herald_core::{
    BaseKey, CodeownersKey, KeptBase, KeptCodeowners, KeptPull, PullKey, Reconciled, RepositoryKey,
    SourceName,
};
use herald_ports::{Pulls, StoreError, Version, Versioned, Written};
use jiff::Timestamp;

use super::{FakeStore, compare_and_set};
use crate::lock;

impl Pulls for FakeStore {
    async fn pull(&self, key: &PullKey) -> Result<Option<Versioned<KeptPull>>, StoreError> {
        Ok(lock(&self.state).pulls.get(key).cloned())
    }

    async fn pulls_of(
        &self,
        repository: &RepositoryKey,
    ) -> Result<Vec<Versioned<KeptPull>>, StoreError> {
        Ok(lock(&self.state)
            .pulls
            .iter()
            .filter(|(key, _)| key.repository == *repository)
            .map(|(_, kept)| kept.clone())
            .collect())
    }

    async fn put_pull(
        &self,
        kept: &KeptPull,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let mut state = lock(&self.state);
        Ok(compare_and_set(
            &mut state.pulls,
            kept.key.clone(),
            kept,
            expected,
        ))
    }

    async fn expire_pulls(&self, before: Timestamp) -> Result<(), StoreError> {
        lock(&self.state)
            .pulls
            .retain(|_, kept| kept.value.closed.is_none_or(|closed| closed.at >= before));
        lock(&self.state)
            .codeowners
            .retain(|_, kept| kept.value.at >= before);
        lock(&self.state)
            .bases
            .retain(|_, kept| kept.value.at >= before);
        Ok(())
    }

    async fn reconciled(
        &self,
        source: &SourceName,
    ) -> Result<Option<Versioned<Reconciled>>, StoreError> {
        Ok(lock(&self.state).reconciled.get(source).cloned())
    }

    async fn put_reconciled(
        &self,
        source: &SourceName,
        reconciled: &Reconciled,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let mut state = lock(&self.state);
        Ok(compare_and_set(
            &mut state.reconciled,
            source.clone(),
            reconciled,
            expected,
        ))
    }

    async fn codeowners(
        &self,
        key: &CodeownersKey,
    ) -> Result<Option<Versioned<KeptCodeowners>>, StoreError> {
        Ok(lock(&self.state).codeowners.get(key).cloned())
    }

    async fn put_codeowners(
        &self,
        kept: &KeptCodeowners,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let mut state = lock(&self.state);
        Ok(compare_and_set(
            &mut state.codeowners,
            kept.key.clone(),
            kept,
            expected,
        ))
    }

    async fn base(&self, key: &BaseKey) -> Result<Option<Versioned<KeptBase>>, StoreError> {
        Ok(lock(&self.state).bases.get(key).cloned())
    }

    async fn put_base(
        &self,
        kept: &KeptBase,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let mut state = lock(&self.state);
        Ok(compare_and_set(
            &mut state.bases,
            kept.key.clone(),
            kept,
            expected,
        ))
    }
}
