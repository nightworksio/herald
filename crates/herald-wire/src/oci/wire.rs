//! What a registry's answers are called, and when an image says it was
//! created: in an annotation, or in its config.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::Deserialize;

use crate::{SourceError, read};

/// What a repository's tag listing is called.
pub const TAGS: &str = "the registry's tags of a repository";

/// What the registry's catalog is called.
pub const CATALOG: &str = "the registry's catalog";

/// What an image's manifest is called.
pub const MANIFEST: &str = "an image's manifest";

/// What an image's config is called.
pub const CONFIG: &str = "an image's config";

/// What the token service's answer is called.
pub const TOKEN: &str = "the registry's token";

/// The annotation that says when an image was created.
const CREATED: &str = "org.opencontainers.image.created";

/// The time the annotations say the image was created, where they say one
/// past the epoch.
pub(super) fn annotated(annotations: &BTreeMap<String, String>) -> Option<Timestamp> {
    annotations
        .get(CREATED)
        .and_then(|created| created.parse().ok())
        .filter(|created| *created > Timestamp::UNIX_EPOCH)
}

#[derive(Deserialize)]
struct Config {
    created: Option<Timestamp>,
}

/// When the image config `body` says the image was created, where it says
/// a time past the epoch.
///
/// # Errors
///
/// When it is not an image config.
pub fn created(limit: usize, body: &[u8]) -> Result<Option<Timestamp>, SourceError> {
    let config: Config = read(CONFIG, limit, body)?;
    Ok(config
        .created
        .filter(|created| *created > Timestamp::UNIX_EPOCH))
}
