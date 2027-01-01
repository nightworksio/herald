use herald_ports::{RecordOptions, StoreError};
use lunarlight_store::{FailedKind, Kv, Versionstamp};

use crate::record_store::RecordStore;
use crate::records::{Blob, RecordBackend, Wrote};

/// The key every record is kept under where a store's options name none.
const PREFIX: &str = "herald";

/// The store a key-value store keeps.
pub type KvStore<K> = RecordStore<KvRecords<K>>;

/// Records kept one value per path in a key-value store (ADR-0005): each
/// path a key of its segments under the store's prefix, each value's
/// versionstamp the token a write names to replace it.
#[derive(Debug)]
pub struct KvRecords<K> {
    kv: K,
    prefix: Vec<String>,
}

impl<K: Kv> KvRecords<K> {
    /// The records `kv` keeps under the key `prefix`.
    #[must_use]
    pub fn new(kv: K, prefix: &str) -> Self {
        Self {
            kv,
            prefix: prefix
                .split('/')
                .filter(|part| !part.is_empty())
                .map(ToOwned::to_owned)
                .collect(),
        }
    }

    /// The store kept in `kv`, under the key `prefix` or `herald` where
    /// none is named, keeping its records as `options` say (ADR-0005).
    #[must_use]
    pub fn kept(kv: K, prefix: Option<&str>, options: RecordOptions) -> KvStore<K> {
        RecordStore::new(Self::new(kv, prefix.unwrap_or(PREFIX))).with(options)
    }

    fn key(&self, path: &str) -> Vec<String> {
        self.prefix
            .iter()
            .cloned()
            .chain(path.split('/').map(ToOwned::to_owned))
            .collect()
    }

    /// The paths of the records in `directory` that `keys` hold, in order.
    fn paths(&self, directory: &str, keys: Vec<Vec<String>>) -> Vec<String> {
        let mut paths: Vec<String> = keys
            .into_iter()
            .filter_map(|key| {
                let path = key.get(self.prefix.len()..)?.join("/");
                (path.len() > directory.len()).then_some(path)
            })
            .collect();
        paths.sort();
        paths
    }
}

/// The record `kv` keeps at `key`, the token of its value's versionstamp.
pub(crate) async fn read<K: Kv>(
    kv: &K,
    key: &[String],
) -> Result<Option<Blob>, lunarlight_store::StoreError> {
    let stamped = kv.get(key).await?;
    Ok(stamped.map(|stamped| Blob {
        token: stamped.versionstamp.0,
        bytes: stamped.value,
    }))
}

/// What a store `answered` of a key that may be longer than it takes:
/// nothing where it refused the key, as it then holds nothing there.
pub(crate) fn unrefused<T: Default>(
    answered: Result<T, lunarlight_store::StoreError>,
) -> Result<T, lunarlight_store::StoreError> {
    match answered {
        Err(error) if error.failed() == FailedKind::Refused => Ok(T::default()),
        answered => answered,
    }
}

/// `bytes` written at `key` in `kv` where its value is still the one
/// `replacing` names, or where it has none when `replacing` is `None`.
pub(crate) async fn write<K: Kv>(
    kv: &K,
    key: &[String],
    bytes: &[u8],
    replacing: Option<&str>,
) -> Result<Wrote, lunarlight_store::StoreError> {
    let expected = replacing.map(|token| Versionstamp(token.to_owned()));
    let written = kv.set_if(key, bytes.to_vec(), expected).await?;
    Ok(if written.is_some() {
        Wrote::Written
    } else {
        Wrote::Conflict
    })
}

/// The value at `key` removed from `kv` where it is still the one
/// `replacing` names; one already gone counts as removed.
pub(crate) async fn remove<K: Kv>(
    kv: &K,
    key: &[String],
    replacing: &str,
) -> Result<Wrote, lunarlight_store::StoreError> {
    if kv
        .delete_if(key, Versionstamp(replacing.to_owned()))
        .await?
    {
        return Ok(Wrote::Written);
    }
    Ok(if kv.get(key).await?.is_none() {
        Wrote::Written
    } else {
        Wrote::Conflict
    })
}

impl<K: Kv> RecordBackend for KvRecords<K> {
    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        Ok(read(&self.kv, &self.key(path)).await?)
    }

    async fn read_earlier(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        Ok(unrefused(read(&self.kv, &self.key(path)).await)?)
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let keys = self.kv.keys(&self.key(directory)).await?;
        Ok(self.paths(directory, keys))
    }

    async fn list_earlier(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let keys = unrefused(self.kv.keys(&self.key(directory)).await)?;
        Ok(self.paths(directory, keys))
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        Ok(write(&self.kv, &self.key(path), bytes, replacing).await?)
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        Ok(remove(&self.kv, &self.key(path), replacing).await?)
    }
}

#[cfg(test)]
mod tests {
    use herald_testing::{FakeKv, store_conformance};
    use lunarlight_store::{Pair, Stamped};

    use super::*;

    /// A store that lists its keys, and no value with them.
    struct Keyed(FakeKv);

    impl Kv for Keyed {
        async fn get(
            &self,
            key: &[String],
        ) -> Result<Option<Stamped>, lunarlight_store::StoreError> {
            self.0.get(key).await
        }

        async fn set_if(
            &self,
            key: &[String],
            value: Vec<u8>,
            expected: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, lunarlight_store::StoreError> {
            self.0.set_if(key, value, expected).await
        }

        async fn delete_if(
            &self,
            key: &[String],
            expected: Versionstamp,
        ) -> Result<bool, lunarlight_store::StoreError> {
            self.0.delete_if(key, expected).await
        }

        async fn list(&self, _: &[String]) -> Result<Vec<Pair>, lunarlight_store::StoreError> {
            let refused = lunarlight_store::StoreError::refused("a value was asked for");
            std::future::ready(Err(refused)).await
        }

        async fn keys(
            &self,
            prefix: &[String],
        ) -> Result<Vec<Vec<String>>, lunarlight_store::StoreError> {
            self.0.keys(prefix).await
        }
    }

    #[test]
    fn a_directory_is_listed_with_no_record_read() {
        let records = KvRecords::new(Keyed(FakeKv::default()), PREFIX);
        for path in ["pins/b.json", "pins/a.json", "ledger/c.json"] {
            assert_eq!(
                pollster::block_on(records.write(path, b"{}", None)),
                Ok(Wrote::Written)
            );
        }
        assert_eq!(
            pollster::block_on(records.list("pins")),
            Ok(vec!["pins/a.json".to_owned(), "pins/b.json".to_owned()])
        );
        assert_eq!(
            pollster::block_on(records.kv.list(&[])),
            Err(lunarlight_store::StoreError::refused(
                "a value was asked for"
            ))
        );
        let kept = pollster::block_on(records.read("pins/a.json"))
            .unwrap()
            .unwrap();
        assert_eq!(
            pollster::block_on(records.remove("pins/a.json", &kept.token)),
            Ok(Wrote::Written)
        );
        assert_eq!(
            pollster::block_on(records.list("pins")),
            Ok(vec!["pins/b.json".to_owned()])
        );
    }

    #[test]
    fn a_kept_store_keeps_its_records_under_the_prefix_named_or_else_herald() {
        let kept = KvRecords::kept(FakeKv::default(), None, RecordOptions::default());
        assert!(format!("{kept:?}").contains(r#"prefix: ["herald"]"#));
        assert!(format!("{kept:?}").contains("seal: None"));
        assert_eq!(pollster::block_on(store_conformance(&kept)), Ok(()));
        let named = KvRecords::kept(
            FakeKv::default(),
            Some("apps/herald"),
            RecordOptions {
                seal: Some(lunarlight_secret::Secret::named("HERALD_STORE_KEY", "k")),
                ..RecordOptions::default()
            },
        );
        assert!(format!("{named:?}").contains(r#"prefix: ["apps", "herald"]"#));
        assert!(format!("{named:?}").contains("seal: Some("));
    }
}
