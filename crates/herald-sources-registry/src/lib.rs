//! herald's registry sources (ADR-0003): a new version of a package on
//! Packagist, crates.io, npm, Docker Hub or PyPI, or a new tag of an image on any
//! OCI registry, becomes an
//! [`Event`](herald_core::Event), parsed without I/O.
//!
//! Registries are polled, a package registry through Lunarlight's client
//! (ADR-0154): what it answers is read into the newest versions.

mod asked;
mod crates_io;
mod docker_hub;
mod kind;
mod namespace;
mod npm;
mod oci;
mod options;
mod package;
mod packagist;
mod pypi;

pub use kind::{CratesIoKind, DockerHubKind, NpmKind, PackagistKind, PyPiKind, RegistrySource};
pub use oci::{OciKind, OciOptions, OciSource};
pub use options::{Declared, RegistryOptions, TagOrdering, Unpublished, VendorListing};
pub use package::{Lister, Registry};
