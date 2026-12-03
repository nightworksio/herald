use herald_core::LinkKey;
use herald_ports::{LinkKeys, StoreError, Version, Versioned, Written};

use super::{Fault, Faulty, refused};
use crate::conformance::link_keys::keyed;

impl LinkKeys for Faulty {
    async fn link_key(&self) -> Result<Option<Versioned<LinkKey>>, StoreError> {
        self.refuses()?;
        let read = self.inner.link_key().await?;
        if self.fault == Fault::HoldsAnUnwrittenLinkKey && read.is_none() {
            return Ok(Some(Versioned {
                value: keyed("held"),
                version: Version(1),
            }));
        }
        Ok(read)
    }

    async fn put_link_key(
        &self,
        key: &LinkKey,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.refuses()?;
        let current = self.inner.link_key().await?;
        match self.fault {
            Fault::OverwritesAnyLinkKeyVersion if expected.is_none() => {
                let version = current.map(|current| current.version);
                self.inner.put_link_key(key, version).await
            }
            Fault::OverwritesAStaleLinkKeyVersion if expected.is_some() => {
                let version = current.map(|current| current.version);
                self.inner.put_link_key(key, version).await
            }
            Fault::KeepsTheFirstLinkKey if expected.is_some() => match current {
                Some(current) => self.inner.put_link_key(&current.value, expected).await,
                None => self.inner.put_link_key(key, expected).await,
            },
            _ => self.inner.put_link_key(key, expected).await,
        }
    }
}

#[test]
fn a_store_that_breaks_its_promises_on_the_status_page_s_link_key_is_refused() {
    refused(&[
        (
            Fault::HoldsAnUnwrittenLinkKey,
            "a new store holds a key for the status page's links",
        ),
        (
            Fault::OverwritesAnyLinkKeyVersion,
            "the status page's link key was written as new over one that exists",
        ),
        (
            Fault::OverwritesAStaleLinkKeyVersion,
            "the status page's link key was written over a stale version",
        ),
        (
            Fault::KeepsTheFirstLinkKey,
            "the status page's link key did not read back as last written",
        ),
    ]);
}
