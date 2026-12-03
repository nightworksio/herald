use herald_core::LinkKey;
use herald_ports::{LinkKeys, StoreError, Version, Versioned, Written};

use super::{Failing, Fault, Refusing, broken};

impl LinkKeys for Failing {
    async fn link_key(&self) -> Result<Option<Versioned<LinkKey>>, StoreError> {
        if self.fault == Fault::ReadsLinkKey {
            return Err(broken());
        }
        self.inner.link_key().await
    }

    async fn put_link_key(
        &self,
        key: &LinkKey,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        match self.fault {
            Fault::WritesLinkKey => Err(broken()),
            Fault::LinkKeyConflict => Ok(Written::Conflict),
            _ => self.inner.put_link_key(key, expected).await,
        }
    }
}

impl LinkKeys for Refusing {
    async fn link_key(&self) -> Result<Option<Versioned<LinkKey>>, StoreError> {
        Err(self.0.clone())
    }

    async fn put_link_key(&self, _: &LinkKey, _: Option<Version>) -> Result<Written, StoreError> {
        Err(self.0.clone())
    }
}
