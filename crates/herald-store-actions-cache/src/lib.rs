//! herald's records kept in generations of the GitHub Actions cache
//! (ADR-0005).
//!
//! Every record lives in one document, and each write saves the next
//! generation of it as a new cache entry. The cache service refuses an entry
//! that exists, so of two runs writing the same generation one is refused:
//! that refusal is the compare-and-set. The newest generation is the newest
//! entry the key's prefix finds. The cache is scoped to the ref a run is on,
//! every run restoring what a run on the default branch saved, and drops
//! what no run reads for a week, so by default a run on the default branch
//! alone saves a generation. A run whose job GitHub gives read-only access
//! to the cache saves none either.

mod kind;
mod mode;

pub use kind::{ActionsCacheKind, DEFAULT_BRANCH, REF};
pub use lunarlight_ci::results::RUNTIME_TOKEN;

mod cache;
mod options;
mod service;

pub use cache::{ActionsCache, ActionsCacheStore, Blobs, CacheRecords};
pub use options::{Saves, StoreOptions};
