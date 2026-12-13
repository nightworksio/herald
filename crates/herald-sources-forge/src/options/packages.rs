//! The keys that choose a forge source's packages (ADR-0035).

use std::num::NonZeroUsize;

use herald_core::{Glob, Signal, domain};
use herald_wire::oci::{MOST_TAGS, MOST_TAGS_ALLOWED, MOVING};

use super::{SourceOptions, globs};
use crate::Forge;

/// Who may see a package's version where its own visibility and its
/// repository's differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PackageVisibility {
    /// The stricter of the package's and the repository's: a public
    /// package of a private repository is private.
    #[default]
    Stricter,
    /// The package's own, whatever its repository's.
    Package,
}

/// Where a source reads its packages' versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PackagesThrough {
    /// The forge's packages API, which lists the owner's packages and
    /// names the repository each is linked to.
    #[default]
    Api,
    /// The container registry: each image `packages` names, the
    /// repository's owner's, read on ghcr.io with the source's token where
    /// it has one, and with an anonymous pull token otherwise.
    Registry,
}

/// The most entries a listing of packages reads where `most_packages` is
/// absent.
pub(crate) const MOST_PACKAGES: NonZeroUsize = NonZeroUsize::new(1_000).unwrap();
/// The most `most_packages` may be.
pub(crate) const MOST_PACKAGES_ALLOWED: usize = 100_000;
/// The types of package GitHub's packages API lists.
pub(crate) const GITHUB_PACKAGE_TYPES: [&str; 6] =
    ["npm", "maven", "rubygems", "docker", "nuget", "container"];

/// The type of package a container image is.
pub(crate) const CONTAINER: &str = "container";

/// How a config reads its packages through the registry.
const THROUGH: &str = "packages_through = \"registry\"";

/// The keys that choose a source's packages.
const PACKAGED: [&str; 8] = [
    "package_types",
    "packages",
    "moving",
    "registry",
    "most_packages",
    "package_visibility",
    "packages_through",
    "most_tags",
];

/// Whether `name` is an image's whole name as the OCI Distribution API
/// writes one: path components of lowercase letters and digits, each
/// beginning and ending with one, joined inside by `.`, `_` or `-`.
pub(crate) fn image_name(name: &str) -> bool {
    name.split('/').all(|component| {
        component.starts_with(|character: char| {
            character.is_ascii_lowercase() || character.is_ascii_digit()
        }) && component.ends_with(|character: char| {
            character.is_ascii_lowercase() || character.is_ascii_digit()
        }) && component.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
    })
}

/// Whether `registry` is a registry's host: a domain, and a port where
/// one follows it.
pub(crate) fn registry_host(registry: &str) -> bool {
    match registry.split_once(':') {
        Some((host, port)) => domain(host) && port.parse::<u16>().is_ok_and(|port| port > 0),
        None => domain(registry),
    }
}

impl SourceOptions {
    /// Whether the keys that choose packages are sound on `forge`, and
    /// given only where some repository the source takes announces them.
    pub(super) fn packages_check(&self, forge: Forge) -> Result<(), String> {
        let given = [
            self.package_types.is_some(),
            !self.packages.is_empty(),
            self.moving.is_some(),
            self.registry.is_some(),
            self.most_packages.is_some(),
            self.package_visibility.is_some(),
            self.packages_through.is_some(),
            self.most_tags.is_some(),
        ];
        let packaged = self.may_take(Signal::Package);
        if let Some(key) = PACKAGED
            .into_iter()
            .zip(given)
            .find_map(|(key, given)| (given && !packaged).then_some(key))
        {
            return Err(format!(
                "{key} chooses packages, which no repository the source takes announces; add \"package\" to signals, or remove {key}"
            ));
        }
        if packaged && forge == Forge::GitHub && !self.pulls() && !self.reads_with_token() {
            return Err(
                "GitHub's packages API answers only with a token that may read packages; give token, read public images through the registry with packages_through = \"registry\", or remove \"package\" from signals".to_owned(),
            );
        }
        if let Some(types) = &self.package_types {
            if types.is_empty() {
                return Err(
                    "package_types names no type; give one, or remove it for every type".to_owned(),
                );
            }
            for kind in types {
                let known = match forge {
                    Forge::GitHub => GITHUB_PACKAGE_TYPES.contains(&kind.as_str()),
                    Forge::GitLab | Forge::Forgejo => {
                        !kind.is_empty()
                            && kind.bytes().all(|byte| {
                                byte.is_ascii_lowercase()
                                    || byte.is_ascii_digit()
                                    || matches!(byte, b'_' | b'-')
                            })
                    }
                };
                if !known {
                    return Err(match forge {
                        Forge::GitHub => format!(
                            "package_types \"{kind}\" is not a type GitHub lists; give {}",
                            GITHUB_PACKAGE_TYPES.join(", ")
                        ),
                        Forge::GitLab | Forge::Forgejo => format!(
                            "package_types \"{kind}\" is not a type; name it as the forge does, in lowercase letters, digits, '_' and '-'"
                        ),
                    });
                }
            }
        }
        if self.pulls() {
            self.pulled_check(forge)?;
        }
        globs(&self.packages).map_err(|reason| format!("packages: {reason}"))?;
        self.moving()
            .map_err(|reason| format!("moving: {reason}"))?;
        if let Some(registry) = &self.registry
            && !registry_host(registry)
        {
            return Err(format!(
                "registry \"{registry}\" is not a registry's host; give it as registry.example or registry.example:5000"
            ));
        }
        if self.most_packages().get() > MOST_PACKAGES_ALLOWED {
            return Err(format!(
                "most_packages is at most {MOST_PACKAGES_ALLOWED}; lower it"
            ));
        }
        if self.most_tags.is_some() && !self.pulls() {
            return Err(format!(
                "most_tags bounds the registry's listing of an image's tags, which {THROUGH} reads; set {THROUGH}, or remove most_tags"
            ));
        }
        if self.most_tags().get() > MOST_TAGS_ALLOWED {
            return Err(format!(
                "most_tags is at most {MOST_TAGS_ALLOWED}; lower it"
            ));
        }
        Ok(())
    }

    /// Whether the source reads its packages through the registry.
    pub(crate) fn pulls(&self) -> bool {
        self.packages_through == Some(PackagesThrough::Registry)
    }

    /// Whether reading packages through the registry is sound: GitHub's,
    /// on a source naming one repository, each of `packages` an image's
    /// whole name, of the container type alone.
    fn pulled_check(&self, forge: Forge) -> Result<(), String> {
        if forge != Forge::GitHub {
            return Err(format!(
                "{THROUGH} reads GitHub's container registry; remove it, as the forge's packages API reads its packages"
            ));
        }
        if self.owner.is_some() {
            return Err(format!(
                "{THROUGH} reads the images packages names of one repository's owner; name repository in place of owner, or remove it"
            ));
        }
        if self
            .package_types
            .iter()
            .flatten()
            .any(|kind| kind != CONTAINER)
        {
            return Err(format!(
                "{THROUGH} reads container images alone; set package_types to [\"{CONTAINER}\"], or remove it"
            ));
        }
        if self.packages.is_empty() {
            return Err(format!(
                "{THROUGH} reads the images packages names, and it names none; name each image"
            ));
        }
        if let Some(name) = self.packages.iter().find(|name| !image_name(name)) {
            return Err(format!(
                "packages \"{name}\" is not an image's whole name, which {THROUGH} reads; name each image as the registry does, in lowercase"
            ));
        }
        if self.most_packages.is_some() {
            return Err(format!(
                "most_packages bounds a listing of packages, which {THROUGH} makes none of; remove it"
            ));
        }
        Ok(())
    }

    /// The globs of the packages announced; every package where none.
    ///
    /// # Errors
    ///
    /// When a glob cannot be read.
    pub(crate) fn packages(&self) -> Result<Vec<Glob>, String> {
        globs(&self.packages)
    }

    /// The globs of the container tags never announced.
    ///
    /// # Errors
    ///
    /// When a glob cannot be read.
    pub(crate) fn moving(&self) -> Result<Vec<Glob>, String> {
        self.moving.as_ref().map_or_else(
            || globs(&MOVING.map(ToOwned::to_owned)),
            |moving| globs(moving),
        )
    }

    /// The most entries one listing of packages reads.
    #[must_use]
    pub(crate) fn most_packages(&self) -> NonZeroUsize {
        self.most_packages.unwrap_or(MOST_PACKAGES)
    }

    /// The most tags the registry's listing of an image reads.
    #[must_use]
    pub(crate) fn most_tags(&self) -> NonZeroUsize {
        self.most_tags.unwrap_or(MOST_TAGS)
    }

    /// Whether some repository it takes may announce an image's tags, which
    /// a listing tells by their identity alone.
    pub(crate) fn may_take_images(&self) -> bool {
        self.may_take(Signal::Package)
            && self
                .package_types
                .as_ref()
                .is_none_or(|types| types.iter().any(|kind| kind == CONTAINER))
    }
}
