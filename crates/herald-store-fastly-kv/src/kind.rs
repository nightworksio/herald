use std::sync::Arc;

use herald_core::SecretRef;
use herald_kinds::{
    Host, KvAt, Local, Offer, Opened, Opening, Permit, StoreConfig, StoreKind, unopened,
};
use herald_ports::RecordOptions;
use herald_records::KvRecords;

use crate::StoreOptions;

/// A Fastly KV Store, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastlyKvKind {}

impl StoreKind for FastlyKvKind {
    const NAME: &str = "fastly-kv";
    const DESCRIPTION: &str = "A Fastly KV Store, on Fastly Compute.";
    const NEEDS: Offer = Offer::FastlyKv;
    const PERMITS: &[Permit] = &[];
    const HOSTS: &[Host] = &[];
    const CARRIES: &[&str] = &[];

    type Options = StoreOptions;
}

/// The most bytes a Fastly KV store keeps in one value: 25 MB.
const MOST_RECORD: usize = 25_000_000;

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        FastlyKvKind::NAME
    }

    fn key(&self) -> Option<&SecretRef> {
        self.key.as_ref()
    }

    fn most_record(&self) -> Option<usize> {
        Some(MOST_RECORD)
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let kv = opening
                .kv(KvAt::FastlyKv {
                    store: self.store(),
                    tombstone: self.tombstone(),
                })
                .await
                .map_err(|error| unopened(FastlyKvKind::NAME, error))?;
            Ok(Opened::Kept(Box::new(KvRecords::kept(
                kv,
                self.prefix.as_deref(),
                options,
            ))))
        })
    }
}

#[cfg(test)]
mod tests {
    use herald_core::RecordKind;

    use super::*;

    fn secret(name: &str) -> SecretRef {
        SecretRef {
            secret: name.to_owned(),
        }
    }

    #[test]
    fn its_options_are_a_fastly_kv_store() {
        let options = StoreOptions {
            key: Some(secret("K")),
            ..StoreOptions::default()
        };
        assert_eq!(options.kind(), "fastly-kv");
        assert_eq!(FastlyKvKind::NAME, "fastly-kv");
        assert_eq!(options.key(), Some(&secret("K")));
        assert_eq!(options.named(), Vec::<&str>::new());
        assert_eq!(options.note(), None);
        assert!(options.keeps(RecordKind::Notes));
        assert_eq!(options.kept_by(RecordKind::Notes), None);
        assert!(!options.reads_posts());
        assert_eq!(options.most_record(), Some(MOST_RECORD));
    }
}
