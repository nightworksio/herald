//! herald's records kept one file per record on a `herald-state` branch of
//! the repository, through GitHub's contents API (ADR-0005).
//!
//! A write names the blob it replaces, and GitHub refuses it when the file
//! changed since it was read: that refusal is the compare-and-set. GitHub
//! may answer a read of the branch with a record as it was before a write
//! it has just taken, so a run reads a record it wrote at the commit its
//! write made.
//! A run's first write makes the branch where it is missing, from a commit
//! with no parent, named by a reference GitHub refuses where one exists.

mod kind;

pub use kind::GitBranchKind;

mod contents;
mod options;
mod store;
mod written;

pub use options::StoreOptions;
pub use store::{BranchRecords, GitBranch, GitBranchStore};
