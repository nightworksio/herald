//! The cursors, owner listings, members and how each source stood, kept
//! one record per path (ADR-0003, ADR-0029, ADR-0125).

use herald_core::{Cursor, Listing, Membership, SourceName, Standings};
use herald_ports::{Cursors, StoreError, Version, Versioned, Written};

use super::RecordStore;
use crate::paths;
use crate::place::Place;
use crate::records::RecordBackend;

impl<R: RecordBackend> Cursors for RecordStore<R> {
    async fn cursor(&self, source: &SourceName) -> Result<Option<Versioned<Cursor>>, StoreError> {
        self.record(&paths::cursor(source)).await
    }

    async fn put_cursor(
        &self,
        source: &SourceName,
        cursor: &Cursor,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::cursor(source), cursor, expected)
            .await
    }

    async fn listing(&self, source: &SourceName) -> Result<Option<Versioned<Listing>>, StoreError> {
        self.record(&paths::listing(source)).await
    }

    async fn put_listing(
        &self,
        source: &SourceName,
        listing: &Listing,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::listing(source), listing, expected)
            .await
    }

    async fn members(&self, source: &SourceName) -> Result<Vec<Versioned<Membership>>, StoreError> {
        let mut found = Vec::new();
        for place in self.places(&paths::members(source)).await? {
            found.extend(self.listed::<Membership>(&place).await?);
        }
        Ok(found)
    }

    async fn member(
        &self,
        source: &SourceName,
        id: &str,
    ) -> Result<Option<Versioned<Membership>>, StoreError> {
        self.listed(&paths::member(source, id)).await
    }

    async fn put_member(
        &self,
        source: &SourceName,
        membership: &Membership,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let path = paths::member(source, &membership.repository.id);
        self.compare_and_set(&path, membership, expected).await
    }

    async fn forget_member(&self, source: &SourceName, id: &str) -> Result<(), StoreError> {
        self.removed(&paths::member(source, id)).await
    }

    async fn standings(&self) -> Result<Option<Versioned<Standings>>, StoreError> {
        self.record(&Place::record(paths::STANDINGS)).await
    }

    async fn put_standings(
        &self,
        standings: &Standings,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&Place::record(paths::STANDINGS), standings, expected)
            .await
    }
}
