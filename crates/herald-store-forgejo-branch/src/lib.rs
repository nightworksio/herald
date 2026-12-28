//! herald's records kept on a `herald-state` branch of a Forgejo repository
//! (ADR-0090), as every store on a branch keeps them (ADR-0156).

mod kind;
mod options;

pub use kind::ForgejoBranchKind;
pub use options::StoreOptions;
