//! The key the status page's links are signed under, one record
//! (ADR-0099 decision 6).

use std::future::{Future, ready};

use herald_core::LinkKey;

use super::{Held, StoreError, Unkept, Version, Versioned, Written};

/// One record holding the key the status page's links are signed under,
/// written with compare-and-set, so the key made once is the one every run
/// reads, and replacing it ends every link signed under the key it replaces
/// (ADR-0099 decision 6).
pub trait LinkKeys: Sync {
    /// The key, where one is kept.
    fn link_key(
        &self,
    ) -> impl Future<Output = Result<Option<Versioned<LinkKey>>, StoreError>> + Send;

    /// Writes `key` if the stored one is at `expected`, or absent when
    /// `expected` is `None`.
    fn put_link_key(
        &self,
        key: &LinkKey,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send;
}

impl LinkKeys for Unkept {
    fn link_key(
        &self,
    ) -> impl Future<Output = Result<Option<Versioned<LinkKey>>, StoreError>> + Send {
        ready(Err(Held::LinkKey.unsupported()))
    }

    fn put_link_key(
        &self,
        _: &LinkKey,
        _: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Err(Held::LinkKey.unsupported()))
    }
}

impl<T: LinkKeys> LinkKeys for Option<&T> {
    async fn link_key(&self) -> Result<Option<Versioned<LinkKey>>, StoreError> {
        match self {
            Some(kept) => kept.link_key().await,
            None => Unkept.link_key().await,
        }
    }

    async fn put_link_key(
        &self,
        key: &LinkKey,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self {
            Some(kept) => kept.put_link_key(key, expected).await,
            None => Unkept.put_link_key(key, expected).await,
        }
    }
}
