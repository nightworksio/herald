//! A Lunarlight key-value store as herald's.

use herald_ports::{Kv, KvError, Pair, Stamped, Versionstamp};

use crate::{
    Herald, pair_to_herald, stamped_to_herald, versionstamp_to_herald, versionstamp_to_lunarlight,
};

/// `error` as herald's: a store that could not do what it was asked, for
/// the store's reason.
#[must_use]
pub fn kv_error_to_herald(error: &lunarlight_store::StoreError) -> KvError {
    KvError::unavailable(error.reason())
}

impl<K: lunarlight_store::Kv> Kv for Herald<K> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, KvError> {
        let found = self
            .0
            .get(key)
            .await
            .map_err(|error| kv_error_to_herald(&error))?;
        Ok(found.map(stamped_to_herald))
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, KvError> {
        let expected = expected.map(versionstamp_to_lunarlight);
        let set = self.0.set_if(key, value, expected).await;
        let set = set.map_err(|error| kv_error_to_herald(&error))?;
        Ok(set.map(versionstamp_to_herald))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, KvError> {
        let expected = versionstamp_to_lunarlight(expected);
        let deleted = self.0.delete_if(key, expected).await;
        deleted.map_err(|error| kv_error_to_herald(&error))
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, KvError> {
        let pairs = self
            .0
            .list(prefix)
            .await
            .map_err(|error| kv_error_to_herald(&error))?;
        Ok(pairs.into_iter().map(pair_to_herald).collect())
    }
}

#[cfg(test)]
mod tests;
