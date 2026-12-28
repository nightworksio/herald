//! The OCI Distribution API as every source reaching a registry reads it:
//! a registry's challenge and token, a repository's tags, and when each
//! tag's image was created (ADR-0042, ADR-0035).

use std::num::NonZeroUsize;

mod failure;
mod reached;
mod repository;
pub mod wire;

pub use failure::Failure;
pub use reached::{Reach, Reached, Uncatalogued, origin_of, registry_at};
pub use repository::{Dated, Listed, Pulled, Repository, Session};

pub use lunarlight_oci::{
    DOCKER_HUB_AUTH, DOCKER_HUB_BLOBS, GHCR, GHCR_BLOBS, PassedOver,
    repository_written as names_repository,
};

/// The tags never announced where a source names none: `latest`, which
/// moves from one image to the next, and the `sha256-<digest>` tags a
/// signature or attestation is pushed under, which name no version.
pub const MOVING: [&str; 2] = ["latest", "sha256-*"];

/// How many tags or repositories one page of a listing asks for, where a
/// source names no other.
pub const LISTED_PAGE: usize = lunarlight_oci::PAGE_TAGS;

/// The most tags a repository's listing reads, where a source names no
/// other.
pub const MOST_TAGS: NonZeroUsize = NonZeroUsize::new(lunarlight_oci::MOST_TAGS).unwrap();

/// The most a source's `most_tags` may be.
pub const MOST_TAGS_ALLOWED: usize = 100_000;

#[cfg(test)]
mod tests;
