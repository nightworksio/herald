//! herald's records kept on a `herald-state` branch of a GitLab project
//! (ADR-0103), as every store on a branch keeps them (ADR-0156).

mod kind;
mod options;

pub use kind::GitLabBranchKind;
pub use options::StoreOptions;
