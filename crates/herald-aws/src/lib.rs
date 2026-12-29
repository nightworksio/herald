//! What every herald crate reaching AWS shares (ADR-0001): where each
//! service is reached in a region's partition, the variables the platform
//! sets, and each request signed with AWS Signature Version 4, for
//! DynamoDB's JSON API and Lambda's invocations alike.

mod endpoint;
mod sigv4;

pub use endpoint::{NO_BASE, base_refused, region_refused};
pub use sigv4::{Signing, Unsigned, signed};

pub use lunarlight_aws::{
    ACCESS_KEY_ID, ENDPOINT_URL, Endpoint, REGION, SECRET_ACCESS_KEY, SESSION_TOKEN,
};
