//! What herald reaches Amazon Bedrock's Converse API with where no Bedrock
//! API key is given: the keys its caller signs each request with, by AWS
//! Signature Version 4, and the region they are scoped to (ADR-0059).

use lunarlight_secret::Secret;

/// What a request is signed with where no Bedrock API key is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    /// The region, such as `eu-west-1`.
    pub region: String,
    /// The access key's id.
    pub access_key_id: Secret<String>,
    /// The secret access key.
    pub secret_access_key: Secret<String>,
    /// A session token, where the credentials are temporary.
    pub session_token: Option<Secret<String>>,
}

/// Whether `region` is written as AWS writes a region's name: lowercase
/// letters, digits and hyphens, from a letter.
#[must_use]
pub fn region(region: &str) -> bool {
    region.starts_with(|first: char| first.is_ascii_lowercase())
        && region
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}
