//! A container image's tags on any registry that serves the OCI
//! Distribution API, or every repository its catalog lists (ADR-0042).

use std::sync::Arc;

use herald_core::{Kind, SecretRef};
use herald_kinds::{
    Bound, Call, Credential, Fault, Host, Permit, Polling, Probed, Remembers, Source, SourceConfig,
    SourceKind, UNDOCUMENTED, Unpolled, When,
};
use herald_ports::{Method, Secret};
use herald_wire::oci::Failure;

mod catalog;
mod image;
mod options;

pub use options::OciOptions;

use catalog::Catalogued;
use image::Image;

/// The kind's name, as a source's `kind` in `herald.toml` writes it.
const KIND: &str = "oci";

/// The most bytes an identity's tag and the record's quoting of it take.
const TAG_BYTES: usize = 128 + 5;

/// The most bytes a repository's name takes in an identity, where the
/// catalog names it.
const REPOSITORY_BYTES: usize = 255;

/// A registry serving the OCI Distribution API, as a kind of source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OciKind {}

impl SourceKind for OciKind {
    const NAME: &str = KIND;
    const DESCRIPTION: &str =
        "A container image's tags on any registry serving the OCI Distribution API.";
    const PERMITS: &[Permit] = &[
        Permit {
            feature: "read a repository's tags, its tags' manifests and their config blobs",
            platform_permission: &["repository:{repository}:pull"],
            why: "a registry that challenges a request issues a token of this scope to read a repository",
            documented: &[
                "https://distribution.github.io/distribution/spec/auth/scope/#resource-actions",
                "https://docs.docker.com/reference/api/registry/auth/",
            ],
            when: When::Set("repository"),
            calls: &[
                Call {
                    method: Method::Get,
                    path: "/v2/*/tags/list",
                },
                Call {
                    method: Method::Get,
                    path: "/v2/*/manifests/{}",
                },
                Call {
                    method: Method::Get,
                    path: "/v2/*/blobs/{}",
                },
            ],
        },
        Permit {
            feature: "list the registry's repositories",
            platform_permission: &[UNDOCUMENTED],
            why: "no registry's documentation names the scope that reads the catalog; herald asks for `registry:catalog:*`",
            documented: &[
                "https://distribution.github.io/distribution/spec/auth/scope/#example-resource-types",
                "https://distribution.github.io/distribution/spec/api/#catalog",
            ],
            when: When::Set("catalog"),
            calls: &[Call {
                method: Method::Get,
                path: "/v2/_catalog",
            }],
        },
        Permit {
            feature: "exchange `username` and `token` for a token of the scope a challenge names",
            platform_permission: &[],
            why: "the token service the registry's challenge names issues it to the credential the registry takes",
            documented: &["https://docs.docker.com/reference/api/registry/auth/"],
            when: When::Always,
            calls: &[Call {
                method: Method::Get,
                path: "/*",
            }],
        },
    ];
    const HOSTS: &[Host] = &[
        Host {
            origin: "{registry}",
            when: When::Always,
        },
        Host {
            origin: "the token service a challenge names, on the registry's own origin or on {auth}, https://auth.docker.io for Docker Hub where unset",
            when: When::Always,
        },
        Host {
            origin: "{blobs}, where the registry redirects a config blob; Docker Hub's and GitHub's blob hosts for their registries where unset",
            when: When::Always,
        },
    ];
    const CARRIES: &[&str] = &[
        "herald's `User-Agent`",
        "`username` and `token`, where set, as Basic auth to the registry and its token service; then the bearer token the service issued",
        "nothing of herald's on a blob's redirect",
    ];

    type File = OciOptions;
    type Options = OciSource;

    fn checked(file: OciOptions) -> Result<OciSource, Fault> {
        file.check()
            .map(|()| OciSource::new(file))
            .map_err(|(key, message)| Fault::at(key, message))
    }
}

/// An `oci` source: the options its table reads into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OciSource {
    /// The options.
    pub options: OciOptions,
    /// Whether the store chose `most_tags`, as the most its records hold
    /// where the options name none.
    pub fitted: bool,
}

impl OciSource {
    /// The source `options` name, its tags bounded by them.
    #[must_use]
    pub const fn new(options: OciOptions) -> Self {
        Self {
            options,
            fitted: false,
        }
    }

    fn image(&self, repository: &str, token: Option<Secret>) -> Image {
        let options = &self.options;
        Image::new(
            Arc::new(options.reached(token)),
            options.repository_of(repository),
            options.visibility(),
        )
        .waiting(options.waits())
    }
}

impl SourceConfig for OciSource {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn token(&self) -> Option<&SecretRef> {
        self.options.token.as_ref()
    }

    fn kinds(&self) -> Vec<Kind> {
        vec![Kind::PACKAGE_VERSION]
    }

    fn backfill(&self) -> usize {
        self.options.backfill
    }

    fn origins(&self) -> bool {
        true
    }

    fn unlisted(&self) -> bool {
        self.options.visibility() != herald_core::Visibility::Public
    }

    fn projects(&self) -> Vec<String> {
        self.options
            .repository
            .iter()
            .map(|repository| self.image(repository, None).project().to_owned())
            .collect()
    }

    fn remembers(&self, _peers: usize) -> Option<Remembers> {
        let repository = self
            .options
            .repository
            .as_ref()
            .map_or(REPOSITORY_BYTES, |repository| {
                self.options.repository_of(repository).len()
            });
        let bound = if self.fitted {
            Bound::Fitted
        } else if self.options.most_tags.is_some() || self.options.remembered.is_some() {
            Bound::Named
        } else {
            Bound::Default
        };
        Some(Remembers {
            identities: self.options.reading().remembered,
            each: self.options.registry_name().len() + 1 + repository + 1 + TAG_BYTES,
            key: self.options.remembering_key(),
            bound,
            per: 1,
            beside: 0,
            besides: &[],
        })
    }

    fn fitted(&self, most: usize, peers: usize) -> Option<Source> {
        let options = OciOptions {
            most_tags: Some(std::num::NonZeroUsize::new(
                self.remembers(peers)?.named(most),
            )?),
            ..self.options.clone()
        };
        options.check().ok()?;
        Some(Source::new(Self {
            options,
            fitted: true,
        }))
    }

    fn poller(&self, token: Option<Credential>, _: bool) -> Polling {
        let token = token.and_then(Credential::named);
        match &self.options.repository {
            Some(repository) => Polling::One(Arc::new(self.image(repository, token))),
            None => Polling::Many(Arc::new(Catalogued::new(
                Arc::new(self.options.reached(token)),
                &self.options,
            ))),
        }
    }
}

/// Why a poll found nothing to read, as `failure` says.
fn unpolled(failure: Failure) -> Unpolled {
    if failure.unreachable {
        Unpolled::Unreachable(failure.why)
    } else {
        Unpolled::Unreadable(failure.why)
    }
}

/// What `failure` says the source's own check found wrong.
fn probed(failure: Failure) -> Probed {
    Probed::gap(failure.key, failure.why)
}

#[cfg(test)]
mod tests;
