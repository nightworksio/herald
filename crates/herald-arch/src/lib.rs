//! The layering of herald's workspace, held over its dependency graph.
//!
//! [`read`] reads the packages of the workspace through Lunarlight's
//! `lunarlight-arch`, and what a build of each alone reaches through its
//! normal and build dependencies, and [`violations`] names every edge and
//! dependency the layers refuse.

use std::path::Path;

mod layer;
mod rules;

pub use layer::Layer;
pub use lunarlight_arch::workspace::{Dependency, Kind, Package};
pub use lunarlight_arch::{Edges, ReadError, Workspace};
pub use rules::{Violation, violations};

/// The workspace whose manifest is in `root`, each package with what a
/// build of it alone reaches through its normal and build dependencies,
/// against the committed lockfile.
///
/// # Errors
///
/// When `cargo metadata` or `cargo tree` cannot read the workspace, as
/// [`ReadError`] says.
pub fn read(root: &Path) -> Result<Workspace, ReadError> {
    Workspace::read(root)?.alone_through(Edges::NormalAndBuild)
}
