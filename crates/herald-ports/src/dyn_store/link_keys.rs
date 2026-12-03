//! The key the status page's links are signed under, read through an
//! erased store (ADR-0099).

use herald_core::LinkKey;

use super::DynStore;
use crate::erased::{Boxed, Erased};
use crate::store::{LinkKeys, Store, StoreError, Version, Versioned, Written};

/// [`LinkKeys`], boxed so a store object answers it.
pub trait DynLinkKeys: Sync {
    /// [`LinkKeys::link_key`].
    fn link_key_boxed(&self) -> Boxed<'_, Result<Option<Versioned<LinkKey>>, StoreError>>;

    /// [`LinkKeys::put_link_key`].
    fn put_link_key_boxed<'a>(
        &'a self,
        key: &'a LinkKey,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>>;
}

impl<S: Store> DynLinkKeys for S {
    fn link_key_boxed(&self) -> Boxed<'_, Result<Option<Versioned<LinkKey>>, StoreError>> {
        Box::pin(async move { self.link_keys().link_key().await })
    }

    fn put_link_key_boxed<'a>(
        &'a self,
        key: &'a LinkKey,
        expected: Option<Version>,
    ) -> Boxed<'a, Result<Written, StoreError>> {
        Box::pin(async move { self.link_keys().put_link_key(key, expected).await })
    }
}

impl LinkKeys for Erased<'_, dyn DynStore + '_> {
    async fn link_key(&self) -> Result<Option<Versioned<LinkKey>>, StoreError> {
        self.0.link_key_boxed().await
    }

    async fn put_link_key(
        &self,
        key: &LinkKey,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.0.put_link_key_boxed(key, expected).await
    }
}
