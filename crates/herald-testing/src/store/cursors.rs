use herald_core::{Cursor, Listing, Membership, SourceName, Standings};
use herald_ports::{Cursors, StoreError, Version, Versioned, Written};

use super::{FakeStore, compare_and_set};
use crate::lock;

impl Cursors for FakeStore {
    async fn cursor(&self, source: &SourceName) -> Result<Option<Versioned<Cursor>>, StoreError> {
        Ok(lock(&self.state).cursors.get(source).cloned())
    }

    async fn put_cursor(
        &self,
        source: &SourceName,
        cursor: &Cursor,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let mut state = lock(&self.state);
        Ok(compare_and_set(
            &mut state.cursors,
            source.clone(),
            cursor,
            expected,
        ))
    }

    async fn listing(&self, source: &SourceName) -> Result<Option<Versioned<Listing>>, StoreError> {
        Ok(lock(&self.state).listings.get(source).cloned())
    }

    async fn put_listing(
        &self,
        source: &SourceName,
        listing: &Listing,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let mut state = lock(&self.state);
        Ok(compare_and_set(
            &mut state.listings,
            source.clone(),
            listing,
            expected,
        ))
    }

    async fn members(&self, source: &SourceName) -> Result<Vec<Versioned<Membership>>, StoreError> {
        Ok(lock(&self.state)
            .members
            .iter()
            .filter(|((owner, _), _)| owner == source)
            .map(|(_, membership)| membership.clone())
            .collect())
    }

    async fn member(
        &self,
        source: &SourceName,
        id: &str,
    ) -> Result<Option<Versioned<Membership>>, StoreError> {
        Ok(lock(&self.state)
            .members
            .get(&(source.clone(), id.to_owned()))
            .cloned())
    }

    async fn put_member(
        &self,
        source: &SourceName,
        membership: &Membership,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let mut state = lock(&self.state);
        let key = (source.clone(), membership.repository.id.clone());
        Ok(compare_and_set(
            &mut state.members,
            key,
            membership,
            expected,
        ))
    }

    async fn forget_member(&self, source: &SourceName, id: &str) -> Result<(), StoreError> {
        lock(&self.state)
            .members
            .remove(&(source.clone(), id.to_owned()));
        Ok(())
    }

    async fn standings(&self) -> Result<Option<Versioned<Standings>>, StoreError> {
        Ok(lock(&self.state).standings.get(&()).cloned())
    }

    async fn put_standings(
        &self,
        standings: &Standings,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let mut state = lock(&self.state);
        Ok(compare_and_set(
            &mut state.standings,
            (),
            standings,
            expected,
        ))
    }
}
