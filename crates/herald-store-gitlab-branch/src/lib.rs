//! herald's records kept on a `herald-state` branch of a GitLab project,
//! through GitLab's REST API (ADR-0103).
//!
//! A record is a directory holding a `born` file and one file named for
//! its version. Every write is one commit of GitLab's commits API whose
//! actions name the files it expects: a new record creates `born` and `1`;
//! a write of version `n` creates `n + 1` and deletes `n`; a removal
//! deletes `n` and `born`. GitLab refuses a commit creating a file that
//! exists or deleting one that does not, and lays it on the branch only
//! as a fast-forward of the head it was made on: that refusal is the
//! compare-and-set.

mod commits;
mod kind;
mod options;
mod store;

pub use kind::GitLabBranchKind;
pub use options::StoreOptions;
pub use store::{BranchRecords, GitLabBranch, GitLabBranchStore};
