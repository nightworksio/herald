//! The layering of herald's workspace, held over its dependency graph.
//!
//! [`Workspace::from_metadata`] reads the packages `cargo metadata` describes,
//! and what a build of each alone reaches as `cargo tree` resolves it, and
//! [`violations`] names every edge and dependency the layers refuse.

mod layer;
mod rules;
mod workspace;

pub use layer::Layer;
pub use rules::{Violation, violations};
pub use workspace::{Dependency, Kind, Package, Workspace};
