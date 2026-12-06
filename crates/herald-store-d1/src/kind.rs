use std::sync::Arc;

use herald_core::SecretRef;
use herald_kinds::{
    Binding, Fronted, Host, Local, Offer, Opened, Opening, Permit, SqlAt, StoreConfig, StoreKind,
    unopened,
};
use herald_ports::RecordOptions;
use herald_records::{Dialect, SqlRecords};

use crate::StoreOptions;

/// Cloudflare D1, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum D1Kind {}

impl StoreKind for D1Kind {
    const NAME: &str = "d1";
    const DESCRIPTION: &str = "Cloudflare D1, through the Worker's binding.";
    const NEEDS: Offer = Offer::D1;
    const PERMITS: &[Permit] = &[];
    const HOSTS: &[Host] = &[];
    const CARRIES: &[&str] = &[];

    type Options = StoreOptions;
}

/// The most bytes D1 keeps in one row: 2 MB.
const MOST_RECORD: usize = 2_000_000;

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        D1Kind::NAME
    }

    fn key(&self) -> Option<&SecretRef> {
        self.key.as_ref()
    }

    fn bound(&self) -> Option<Binding<'_>> {
        Some(Binding::D1(self.binding()))
    }

    fn fronted(&self) -> Option<Fronted<'_>> {
        Some(Fronted {
            at: SqlAt::D1(self.binding()),
            tokens: &self.tokens,
            token: self.token(),
        })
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
            let opened = |error| unopened(D1Kind::NAME, error);
            let sql = opening
                .sql(SqlAt::D1(self.binding()))
                .await
                .map_err(opened)?;
            let store = SqlRecords::kept(sql, Dialect::Sqlite, options)
                .await
                .map_err(|error| opened(error.to_string()))?;
            Ok(Opened::Kept(Box::new(store)))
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
    fn its_options_are_a_d1_store() {
        let options = StoreOptions {
            key: Some(secret("K")),
            ..StoreOptions::default()
        };
        assert_eq!(options.kind(), "d1");
        assert_eq!(D1Kind::NAME, "d1");
        assert_eq!(options.key(), Some(&secret("K")));
        assert_eq!(options.named(), Vec::<&str>::new());
        assert_eq!(options.note(), None);
        assert!(options.keeps(RecordKind::Notes));
        assert_eq!(options.kept_by(RecordKind::Notes), None);
        assert!(!options.reads_posts());
        assert_eq!(options.most_record(), Some(MOST_RECORD));
        assert_eq!(options.bound(), Some(Binding::D1("HERALD_DB")));
        assert_eq!(
            options.fronted(),
            Some(Fronted {
                at: SqlAt::D1("HERALD_DB"),
                tokens: &[],
                token: "HERALD_STORE_TOKEN",
            })
        );
    }
}
