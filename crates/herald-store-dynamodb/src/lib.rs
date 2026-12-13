//! herald's records kept one item per record in an AWS DynamoDB table
//! (ADR-0005), for the Lambda, the CLI and any driver that reaches AWS over
//! HTTP.
//!
//! The table is Lunarlight's DynamoDB store, in Lunarlight's layout: each
//! record an item whose string partition key `pk` is `herald/` and whose
//! string sort key `sk` is its path written as Lunarlight writes a key's
//! parts, its bytes in `value` and its versionstamp in `stamp`.
//! Each write names the versionstamp it replaces in a condition DynamoDB
//! checks as it writes: that is the compare-and-set, and every write draws
//! a versionstamp no write had before. Every request is signed with AWS
//! Signature Version 4.

mod kind;

pub use kind::DynamodbKind;

mod dynamodb;
mod options;

pub use dynamodb::{Credentials, Dynamodb, DynamodbStore, DynamodbTable};
pub use options::{StoreOptions, TABLE};
