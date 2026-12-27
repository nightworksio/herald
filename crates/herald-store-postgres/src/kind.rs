use std::sync::Arc;

use herald_core::SecretRef;
use herald_kinds::{
    Host, Job, Local, Offer, Opened, Opening, Permit, SqlAt, StoreConfig, StoreKind, When, unopened,
};
use herald_ports::RecordOptions;
use herald_records::SqlRecords;

use crate::StoreOptions;

/// Postgres, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostgresKind {}

impl StoreKind for PostgresKind {
    const NAME: &str = "postgres";
    const DESCRIPTION: &str = "A Postgres database.";
    const NEEDS: Offer = Offer::Postgres;
    const PERMITS: &[Permit] = &[Permit {
        feature: "make its tables where they are missing, and read and write their rows",
        platform_permission: &[
            "`CREATE` on the schema, and `SELECT`, `INSERT`, `UPDATE` and `DELETE` on `herald_records` and `herald_meta`",
        ],
        why: "Postgres checks each statement against the role's privileges: a table is made with `CREATE` on its schema, and each row read or written with the table's privilege of that name",
        documented: &["https://www.postgresql.org/docs/current/ddl-priv.html"],
        when: When::Always,
        job: Job::Apart,
        calls: &[],
    }];
    const HOSTS: &[Host] = &[Host {
        origin: "the database the secret `url` names",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "the role and password the connection URL names",
        "each record, sealed with the store's key where it names one, and its path",
    ];

    type Options = StoreOptions;
}

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        PostgresKind::NAME
    }

    fn key(&self) -> Option<&SecretRef> {
        self.key.as_ref()
    }

    fn checked(&self) -> Result<(), (&'static str, String)> {
        self.overlong().map_or(Ok(()), Err)
    }

    fn named(&self) -> Vec<&str> {
        vec![self.url.secret.as_str()]
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let url = opening
                .secret(
                    self.url.secret.as_str(),
                    "the postgres store reads its connection URL from it",
                )
                .await?;
            let at = SqlAt::Postgres {
                url: &url,
                connect: self.connect_timeout(),
                statement: self.statement_timeout(),
                answer: self.answer_timeout(),
            };
            let opened = |error| unopened(PostgresKind::NAME, error);
            let sql = opening.sql(at).await.map_err(opened)?;
            let store = SqlRecords::kept(sql, options)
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
    fn its_options_are_a_postgres_store() {
        let options = StoreOptions {
            url: secret("URL"),
            connect_timeout: None,
            statement_timeout: None,
            answer_timeout: None,
            key: Some(secret("K")),
        };
        assert_eq!(options.kind(), "postgres");
        assert_eq!(PostgresKind::NAME, "postgres");
        assert_eq!(options.key(), Some(&secret("K")));
        assert_eq!(options.named(), vec!["URL"]);
        assert_eq!(options.note(), None);
        assert!(options.keeps(RecordKind::Notes));
        assert_eq!(options.kept_by(RecordKind::Notes), None);
        assert!(!options.reads_posts());
    }

    #[test]
    fn its_options_are_refused_where_a_timeout_is_longer_than_postgres_holds() {
        let most = herald_core::Duration(lunarlight_store_postgres_dialect::MOST_TIMEOUT_SIGNED);
        let over = herald_core::Duration(
            lunarlight_store_postgres_dialect::MOST_TIMEOUT_SIGNED
                .saturating_add(jiff::SignedDuration::from_millis(1)),
        );
        let options = StoreOptions {
            url: secret("URL"),
            connect_timeout: Some(most),
            statement_timeout: Some(most),
            answer_timeout: Some(most),
            key: None,
        };
        assert_eq!(options.checked(), Ok(()));
        let refused = StoreOptions {
            answer_timeout: Some(over),
            ..options
        };
        assert_eq!(
            refused.checked(),
            Err((
                "answer_timeout",
                "2147483648ms is longer than Postgres holds: a timeout is at most 2147483647ms"
                    .to_owned()
            ))
        );
    }
}
