use std::sync::Arc;

use herald_aws::{base_refused, region_refused};
use herald_core::SecretRef;
use herald_kinds::{Host, Job, Local, Opened, Opening, Permit, StoreConfig, StoreKind, When, call};
use herald_ports::RecordOptions;
use lunarlight_http::Method;

use crate::{Dynamodb, StoreOptions};

/// What the table must be for one herald to claim an announcement, which
/// DynamoDB does not say of it.
const REACHED: &str = "herald keeps its records in DynamoDB: every herald must reach the table in one region, or it must be a global table with multi-Region strong consistency (MRSC); over any other global table, two in different regions can each think they were first, and post the same announcement twice";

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

    fn checked(&self) -> Result<(), (&'static str, String)> {
        if let Some(why) = self.region.as_deref().and_then(region_refused) {
            return Err(("region", why.to_owned()));
        }
        match self.endpoint.as_deref().and_then(base_refused) {
            Some(why) => Err(("endpoint", why.to_owned())),
            None => Ok(()),
        }
    }

    fn named(&self) -> Vec<&str> {
        self.secrets().to_vec()
    }

    fn needs(&self) -> Option<&'static str> {
        Some(REACHED)
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let table = Dynamodb::reached(self, &opening.secrets()).await?;
            let http = opening.connect(table.api())?;
            let store = table.store(http, opening.clock(), opening.nonce(), options)?;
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
        assert_eq!(options.needs(), Some(REACHED));
        assert!(options.keeps(RecordKind::Notes));
        assert_eq!(options.kept_by(RecordKind::Notes), None);
        assert!(!options.reads_posts());
        assert_eq!(options.most_record(), Some(MOST_RECORD));
    }

    #[test]
    fn a_region_or_an_endpoint_no_request_can_be_signed_for_is_refused() {
        let options = |json: &str| serde_json::from_str::<StoreOptions>(json).unwrap();
        assert_eq!(
            options(r#"{"region": "eu-west-1", "endpoint": "http://localhost:8000"}"#).checked(),
            Ok(())
        );
        assert_eq!(
            options(r#"{"region": "eu_west_1"}"#).checked(),
            Err((
                "region",
                "it is no AWS region; write it as AWS names it, in lower-case ASCII letters, digits and `-`, such as \"eu-west-1\"".to_owned()
            ))
        );
        assert_eq!(
            options(r#"{"endpoint": "localhost:8000"}"#).checked(),
            Err((
                "endpoint",
                "it is not an http:// or https:// URL with a host; give the endpoint's base URL, such as \"http://localhost:8000\"".to_owned()
            ))
        );
    }
}
