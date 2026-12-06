use std::sync::Arc;

use herald_core::SecretRef;
use herald_kinds::{Host, Job, Local, Opened, Opening, Permit, StoreConfig, StoreKind, When, call};
use herald_ports::Erased;
use herald_ports::{Method, RecordOptions};

use crate::{Dynamodb, StoreOptions};

/// DynamoDB, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamodbKind {}

impl StoreKind for DynamodbKind {
    const NAME: &str = "dynamodb";
    const DESCRIPTION: &str = "An AWS DynamoDB table.";
    const PERMITS: &[Permit] = &[Permit {
        feature: "keep each record as an item of the table: read, query, put and delete items",
        platform_permission: &[
            "`dynamodb:GetItem`, `dynamodb:Query`, `dynamodb:PutItem` and `dynamodb:DeleteItem` on the table",
        ],
        why: "AWS maps each DynamoDB operation herald calls to the IAM action of its name",
        documented: &[
            "https://docs.aws.amazon.com/service-authorization/latest/reference/list_amazondynamodb.html",
        ],
        when: When::Always,
        job: Job::Apart,
        calls: &[call(Method::Post, "/")],
    }];
    const HOSTS: &[Host] = &[Host {
        origin: "`{endpoint=https://dynamodb.{region}.amazonaws.com}`",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "a signature made with AWS Signature Version 4 from the store's credentials, its session token where it names one, and herald's `User-Agent`",
        "the table's name, and each operation's name as `x-amz-target`",
        "each record, sealed with the store's key where it names one, and its path",
    ];

    type Options = StoreOptions;
}

/// The most bytes DynamoDB keeps in one item, its key and attribute names
/// among them: 400 KB.
const MOST_RECORD: usize = 400_000;

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        DynamodbKind::NAME
    }

    fn key(&self) -> Option<&SecretRef> {
        self.key.as_ref()
    }

    fn most_record(&self) -> Option<usize> {
        Some(MOST_RECORD)
    }

    fn named(&self) -> Vec<&str> {
        self.secrets().to_vec()
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let table = Dynamodb::reached(self, &Erased(opening.secrets())).await?;
            let http = opening.connect(table.api())?;
            Ok(Opened::Kept(Box::new(
                table
                    .store(http, opening.clock(), opening.nonce())
                    .with(options),
            )))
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
    fn its_options_are_a_dynamodb_store() {
        let options = StoreOptions {
            key: Some(secret("K")),
            ..StoreOptions::default()
        };
        assert_eq!(options.kind(), "dynamodb");
        assert_eq!(DynamodbKind::NAME, "dynamodb");
        assert_eq!(options.key(), Some(&secret("K")));
        assert_eq!(
            options.named(),
            vec![
                "AWS_ACCESS_KEY_ID",
                "AWS_SECRET_ACCESS_KEY",
                "AWS_SESSION_TOKEN"
            ]
        );
        assert_eq!(options.note(), None);
        assert!(options.keeps(RecordKind::Notes));
        assert_eq!(options.kept_by(RecordKind::Notes), None);
        assert!(!options.reads_posts());
        assert_eq!(options.most_record(), Some(MOST_RECORD));
    }
}
