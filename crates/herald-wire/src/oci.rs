//! The OCI Distribution API as every source reaching a registry reads it:
//! a registry's challenge and token, a repository's tags, and when each
//! tag's image was created (ADR-0042, ADR-0035).

use std::num::NonZeroUsize;

mod repository;
mod session;
pub mod wire;

pub use repository::{Dated, Listed, Pulled, Repository};
pub use session::{Blob, Failure, Reach, Reached, Session, origin_of};

pub use lunarlight_oci::{DOCKER_HUB_AUTH, GHCR};

/// Where GitHub's container registry redirects a blob to.
pub const GHCR_BLOBS: [&str; 1] = [lunarlight_oci::GHCR_BLOBS];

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

/// Whether `repository` is written as a registry names a repository: names
/// of letters, digits, '.', '_' and '-', joined by '/'.
#[must_use]
pub fn names_repository(repository: &str) -> bool {
    herald_core::path_of_names(repository, 1..=usize::MAX)
}

#[cfg(test)]
mod tests;
