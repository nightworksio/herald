//! herald's records kept on a `herald-state` branch of a GitHub repository
//! (ADR-0005), as every store on a branch keeps them (ADR-0156).

mod kind;
mod options;

pub use kind::GitBranchKind;
pub use options::StoreOptions;
