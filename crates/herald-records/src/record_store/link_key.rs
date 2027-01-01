//! The key the status page's links are signed under, one record
//! (ADR-0099).

use herald_core::LinkKey;
use herald_ports::{LinkKeys, StoreError, Version, Versioned, Written};

use super::RecordStore;
use crate::paths;
use crate::place::Place;
use crate::records::RecordBackend;

impl<R: RecordBackend> LinkKeys for RecordStore<R> {
    async fn link_key(&self) -> Result<Option<Versioned<LinkKey>>, StoreError> {
        self.record(&Place::record(paths::LINK_KEY)).await
    }

    async fn put_link_key(
        &self,
        key: &LinkKey,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&Place::record(paths::LINK_KEY), key, expected)
            .await
    }
}
