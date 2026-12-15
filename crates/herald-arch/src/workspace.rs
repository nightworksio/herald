use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::Command;

use cargo_metadata::{DependencyKind, Metadata, PackageId};

/// How a package depends on another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A dependency of the package's own code.
    Normal,
    /// A dependency of its tests, examples and benchmarks only.
    Dev,
    /// A dependency of its build script.
    Build,
}

/// One dependency a workspace package declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The depended-on package's name.
    pub name: String,
    /// How it is depended on.
    pub kind: Kind,
    /// Whether only a feature turns it on.
    pub optional: bool,
}

/// One package of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// The package's name.
    pub name: String,
    /// The dependencies it declares.
    pub dependencies: Vec<Dependency>,
    /// Every package its normal and build dependencies reach, transitively,
    /// in a build of it alone with its own default features.
    pub reaches: BTreeSet<String>,
    /// Whether its directory carries a `clippy.toml` of its own.
    pub own_clippy_config: bool,
}

/// The workspace's packages, as the rules read them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Workspace {
    /// Every member of the workspace.
    pub packages: Vec<Package>,
}

impl Workspace {
    /// The workspace `cargo metadata` describes, each package's reach read
    /// from `cargo tree` for a build of that package alone.
    ///
    /// # Errors
    ///
    /// When `cargo tree` cannot resolve one of its packages.
    pub fn from_metadata(metadata: &Metadata) -> io::Result<Self> {
        let manifest = metadata.workspace_root.join("Cargo.toml");
        let packages = metadata
            .workspace_packages()
            .into_iter()
            .map(|package| {
                Ok(Package {
                    name: package.name.to_string(),
                    dependencies: package
                        .dependencies
                        .iter()
                        .map(|dependency| Dependency {
                            name: dependency.name.clone(),
                            kind: kind(dependency.kind),
                            optional: dependency.optional,
                        })
                        .collect(),
                    reaches: alone(manifest.as_std_path(), &package.id)?,
                    own_clippy_config: package
                        .manifest_path
                        .parent()
                        .is_some_and(|directory| directory.join("clippy.toml").is_file()),
                })
            })
            .collect::<io::Result<_>>()?;
        Ok(Self { packages })
    }

    /// Whether `name` is a member of the workspace.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.packages.iter().any(|package| package.name == name)
    }
}

fn kind(kind: DependencyKind) -> Kind {
    match kind {
        DependencyKind::Development => Kind::Dev,
        DependencyKind::Build => Kind::Build,
        _ => Kind::Normal,
    }
}

fn alone(manifest: &Path, package: &PackageId) -> io::Result<BTreeSet<String>> {
    let output = Command::new(env::var_os("CARGO").unwrap_or(OsString::from("cargo")))
        .arg("tree")
        .arg("--manifest-path")
        .arg(manifest)
        .args([
            "--package",
            &package.repr,
            "--edges",
            "normal,build",
            "--target",
            "all",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--locked",
        ])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(reached(&String::from_utf8_lossy(&output.stdout)))
}

fn reached(listing: &str) -> BTreeSet<String> {
    listing
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use cargo_metadata::PackageId;

    use super::{alone, reached};

    #[test]
    fn a_listing_names_every_package_below_its_root_once() {
        let listing = "app v0.1.0 (/work/app)\nlib v0.1.0 (/work/lib)\nserde_derive v1.0.228 (proc-macro)\n\nlib v0.1.0 (/work/lib) (*)\nserde v1.0.228\n";
        assert_eq!(
            reached(listing)
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["lib", "serde", "serde_derive"]
        );
    }

    #[test]
    fn a_package_reaches_what_cargo_lists_for_it_alone_and_one_cargo_cannot_resolve_is_an_error() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
        let missing = PackageId {
            repr: "no-such-package".to_owned(),
        };
        let error = alone(&manifest, &missing).unwrap_err();
        assert!(error.to_string().contains("no-such-package"), "{error}");
        let core = PackageId {
            repr: "herald-core".to_owned(),
        };
        let reaches = alone(&manifest, &core).unwrap();
        assert!(reaches.contains("jiff"), "{reaches:?}");
        assert!(!reaches.contains("herald-core"), "{reaches:?}");
    }
}
