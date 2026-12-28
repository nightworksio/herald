use std::collections::BTreeMap;

use herald_core::itself::USER_AGENT;
use herald_core::{
    Address, Cursor, Draft, Event, Kind, Origin, Polled, Problem, RELEASE_LINK, Signal, Visibility,
    pep440_prerelease, prerelease_version, status, versioned,
};
use herald_kinds::Unpolled;
use herald_wire::{Reading, SourceError};
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::DynHttp;
use lunarlight_registry::{
    Answered, Api, Limits, MOST_PAGE, Release, Releases, Revisited, normalized_project,
};

use crate::asked::{Asker, Stopped, found};
use crate::docker_hub;
use crate::options::{RegistryOptions, TagOrdering};

/// A registry whose package versions herald announces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registry {
    /// Packagist, PHP's registry.
    Packagist,
    /// crates.io, Rust's registry.
    CratesIo,
    /// The npm registry.
    Npm,
    /// Docker Hub, whose tags are a repository's versions.
    DockerHub,
    /// PyPI, Python's package index, or any index serving its Simple API.
    PyPi,
}

/// A registry that lists a namespace of its packages (ADR-0039).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lister {
    /// Packagist, by vendor.
    Packagist,
    /// crates.io, by owner.
    CratesIo,
    /// The npm registry, by scope.
    Npm,
    /// Docker Hub, by namespace.
    DockerHub,
}

/// One package on one registry, whose versions are asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Package {
    registry: Registry,
    api: String,
    name: String,
    reading: Reading,
    ordering: TagOrdering,
    visibility: Visibility,
}

/// What a poll finds of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    /// Nothing changed since the poll before.
    Unchanged,
    /// The registry has no such package.
    Missing,
    /// Its newest versions.
    Versions(Box<Polled>),
}

impl From<Registry> for lunarlight_registry::Registry {
    fn from(registry: Registry) -> Self {
        match registry {
            Registry::Packagist => Self::Packagist,
            Registry::CratesIo => Self::CratesIo,
            Registry::Npm => Self::Npm,
            Registry::DockerHub => Self::DockerHub,
            Registry::PyPi => Self::PyPi,
        }
    }
}

impl Registry {
    /// How a package is written on the registry.
    #[must_use]
    pub const fn shape(self) -> &'static str {
        match self {
            Self::Packagist => "vendor/name",
            Self::CratesIo => "the crate's name",
            Self::Npm => "the package's name, or @scope/name",
            Self::DockerHub => "the repository, such as library/caddy or caddy",
            Self::PyPi => "the project's name, beginning and ending with a letter or digit",
        }
    }

    /// Every registry.
    pub const ALL: [Self; 5] = [
        Self::Packagist,
        Self::CratesIo,
        Self::Npm,
        Self::DockerHub,
        Self::PyPi,
    ];

    /// Its name, as a source's `kind` in `herald.toml` writes it.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Packagist => "packagist",
            Self::CratesIo => "crates-io",
            Self::Npm => "npm",
            Self::DockerHub => "docker-hub",
            Self::PyPi => "pypi",
        }
    }

    /// How it lists a namespace of its packages, where it lists one.
    #[must_use]
    pub const fn lister(self) -> Option<Lister> {
        match self {
            Self::Packagist => Some(Lister::Packagist),
            Self::CratesIo => Some(Lister::CratesIo),
            Self::Npm => Some(Lister::Npm),
            Self::DockerHub => Some(Lister::DockerHub),
            Self::PyPi => None,
        }
    }

    /// What the registry's answer of a package's versions is called.
    pub(crate) const fn versions(self) -> &'static str {
        match self {
            Self::Packagist => "Packagist's versions",
            Self::CratesIo => "crates.io's versions",
            Self::Npm => "npm's packument",
            Self::DockerHub => "Docker Hub's tags",
            Self::PyPi => "the index's project page",
        }
    }

    /// The page the registry's own site shows `version` of `package` on,
    /// where `package` is written as the registry names one.
    pub(crate) fn page(self, package: &str, version: &str) -> Option<String> {
        self.public().package(package).ok()?.page(version)
    }

    /// The registry's public API, as Lunarlight asks it.
    fn public(self) -> Api {
        Api::public(self.into()).identified(USER_AGENT)
    }

    /// The base URL of its public API.
    pub(crate) fn public_api(self) -> &'static str {
        lunarlight_registry::Registry::from(self).public_api()
    }

    /// The most bytes of its answer parsed where a source sets no other.
    pub(crate) fn most_answer(self) -> usize {
        lunarlight_registry::Registry::from(self).most_answer()
    }

    /// The most versions one page of its listing holds, where it lists a
    /// package's versions page by page.
    pub(crate) fn most_page(self) -> Option<usize> {
        lunarlight_registry::Registry::from(self)
            .pages()
            .then_some(MOST_PAGE)
    }

    /// Whether `package` is written as the registry names a package: of
    /// letters, digits, '.', '_' and '-', in as many names as it takes,
    /// npm's scoped packages as `@scope/name`, and a PyPI project's name
    /// beginning and ending with a letter or digit.
    #[must_use]
    pub fn writes_package(self, package: &str) -> bool {
        self.public().package(package).is_ok()
    }

    /// Whether the registry takes a token.
    #[must_use]
    pub const fn takes_token(self) -> bool {
        matches!(
            self,
            Self::Npm | Self::Packagist | Self::DockerHub | Self::PyPi
        )
    }

    /// Whether its token belongs to an account the source names: Docker
    /// Hub's personal access tokens are exchanged with their username, and
    /// a private Python index takes its token as HTTP Basic beside one.
    #[must_use]
    pub const fn names_its_account(self) -> bool {
        matches!(self, Self::DockerHub | Self::PyPi)
    }

    /// Whether it exchanges its token for a short-lived bearer token
    /// before a request: Docker Hub does.
    #[must_use]
    pub const fn exchanges_its_token(self) -> bool {
        matches!(self, Self::DockerHub)
    }

    /// Whether the registry's versions include tags that move, such as
    /// Docker Hub's `latest`.
    #[must_use]
    pub const fn moving_tags(self) -> bool {
        matches!(self, Self::DockerHub)
    }
}

impl Lister {
    /// Every registry that lists a namespace.
    pub const ALL: [Self; 4] = [Self::Packagist, Self::CratesIo, Self::Npm, Self::DockerHub];

    /// The registry it is.
    #[must_use]
    pub const fn registry(self) -> Registry {
        match self {
            Self::Packagist => Registry::Packagist,
            Self::CratesIo => Registry::CratesIo,
            Self::Npm => Registry::Npm,
            Self::DockerHub => Registry::DockerHub,
        }
    }

    /// What its namespace listing is called in an error.
    pub(crate) const fn listing(self) -> &'static str {
        match self {
            Self::Packagist => "a vendor's packages",
            Self::CratesIo => "crates.io's crates of an owner",
            Self::Npm => "npm's organization packages",
            Self::DockerHub => "Docker Hub's repositories of a namespace",
        }
    }

    /// The key that names a namespace of its packages in `herald.toml`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Packagist => "vendor",
            Self::CratesIo => "owner",
            Self::Npm => "scope",
            Self::DockerHub => "namespace",
        }
    }

    /// How a namespace of its packages is written.
    #[must_use]
    pub const fn shape(self) -> &'static str {
        match self {
            Self::Packagist => "the vendor's name, such as monolog",
            Self::CratesIo => "user:<login> or team:github:<org>:<team>",
            Self::Npm => "@scope",
            Self::DockerHub => "the namespace's name, such as bitnami",
        }
    }

    /// Whether `namespace` is written as the registry writes a namespace.
    #[must_use]
    pub fn writes(self, namespace: &str) -> bool {
        self.registry().public().namespace(namespace).is_ok()
    }

    /// Whether its namespace listing says who may see each package.
    #[must_use]
    pub const fn lists_visibility(self) -> bool {
        matches!(self, Self::DockerHub)
    }

    /// Whether it lists a namespace page by page.
    #[must_use]
    pub const fn pages(self) -> bool {
        matches!(self, Self::CratesIo | Self::DockerHub)
    }

    /// The most packages one page of its namespace listing holds.
    #[must_use]
    pub const fn listed_page(self) -> usize {
        match self {
            Self::CratesIo | Self::DockerHub => MOST_PAGE,
            Self::Npm | Self::Packagist => usize::MAX,
        }
    }
}

impl Package {
    /// The package `name` on `registry`, asked as `options` say.
    pub(crate) fn new(registry: Registry, name: &str, options: &RegistryOptions) -> Self {
        let name = match registry {
            Registry::DockerHub if !name.contains('/') => {
                format!("{}/{name}", docker_hub::OFFICIAL)
            }
            _ => name.to_owned(),
        };
        Self {
            registry,
            api: options.base(registry),
            name,
            reading: options.reading(registry),
            ordering: options.ordering.unwrap_or_default(),
            visibility: options.visibility(),
        }
    }

    /// How a poll of it reads.
    pub(crate) const fn reading(&self) -> Reading {
        self.reading
    }

    /// The registry.
    pub(crate) const fn registry(&self) -> Registry {
        self.registry
    }

    /// The package's name, as the registry names it.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// The name its events give as their project: the package's, without
    /// Docker Hub's `library/` for an official image.
    pub(crate) fn project(&self) -> &str {
        match self.registry {
            Registry::DockerHub => docker_hub::project(&self.name),
            _ => &self.name,
        }
    }

    /// Where its events come from: the registry at its API's host, the
    /// package's scope, vendor or namespace, and the package, seen as the
    /// source sees its packages.
    pub(crate) fn origin(&self) -> Origin {
        let owner = self
            .name
            .rsplit_once('/')
            .map_or("", |(owner, _)| owner.trim_start_matches('@'));
        let host = Address::parse(&self.api)
            .as_ref()
            .map(Address::authority)
            .unwrap_or_default();
        Origin {
            visibility: self.visibility,
            ..Origin::of_package(self.registry.kind(), &host, owner, &self.name)
        }
    }

    /// The package as Lunarlight asks for it.
    fn asked(&self, asker: &Asker) -> Result<lunarlight_registry::Package, Stopped> {
        let limits = Limits::new()
            .answer(self.reading.parse)
            .page(self.reading.page)
            .pages(self.reading.pages)
            .versions(usize::MAX);
        Ok(asker.at(limits)?.package(&self.name)?)
    }

    /// The moment a poll reads the versions back to, where the poll before
    /// marked `since` and the registry lists them in an order a moment
    /// stops: Docker Hub's tags by name are in none. It is just before the
    /// mark, as a version made at the mark may be one the poll before did
    /// not read (ADR-0128 decision 2).
    fn back(&self, since: Option<Timestamp>) -> Option<Timestamp> {
        since
            .filter(|_| self.ordering == TagOrdering::LastUpdated)
            .and_then(|since| since.checked_sub(SignedDuration::from_nanos(1)).ok())
    }

    /// What `asker` finds of the package through `http`, where it changed
    /// since `cursor`.
    ///
    /// # Errors
    ///
    /// When the registry is not reached, refuses, or answers what is not the
    /// package's versions, or a version makes no event.
    pub(crate) async fn found(
        &self,
        http: &dyn DynHttp,
        asker: &Asker,
        cursor: Option<&Cursor>,
    ) -> Result<Found, Unpolled> {
        let what = self.registry.versions();
        let unread = |stopped: Stopped| asker.unpolled(what, &stopped);
        let since = cursor.and_then(|cursor| cursor.reached.get(Signal::Package.name()).copied());
        let back = self.back(since);
        let package = self.asked(asker).map_err(unread)?;
        let mut versions = package.versions().tags_by(self.ordering.into());
        if let Some(back) = back {
            versions = versions.since(back);
        }
        let conditional = versions.conditional(
            cursor.and_then(|cursor| cursor.etag.as_deref()),
            cursor.and_then(|cursor| cursor.last_modified.as_deref()),
        );
        match found(http, conditional).await.map_err(unread)? {
            Revisited::Unchanged => Ok(Found::Unchanged),
            Revisited::Answered(Answered::Missing) => Ok(Found::Missing),
            Revisited::Answered(Answered::Found(releases)) => {
                let cut = back.is_some() && !releases.reached() && !releases.whole();
                self.polled(&package, &releases, since)
                    .map(|polled| Found::Versions(Box::new(Polled { cut, ..polled })))
                    .map_err(Unpolled::unread)
            }
        }
    }

    /// Why a poll that finds no such package fails.
    pub(crate) fn missing(&self) -> Unpolled {
        Unpolled::unread(SourceError::Answered {
            what: self.registry.versions(),
            status: status::NOT_FOUND,
        })
    }

    /// The newest of `releases`, the newest first: a page of them, and each
    /// published at or after `since`, when the newest the poll before read
    /// was (ADR-0128). A version the registry gives no time is left out, but
    /// on a Python index, whose page is then one herald does not read
    /// (ADR-0123).
    fn polled(
        &self,
        package: &lunarlight_registry::Package,
        releases: &Releases,
        since: Option<Timestamp>,
    ) -> Result<Polled, SourceError> {
        let mut dated = Vec::new();
        for release in releases.releases() {
            match release.published() {
                Some(published) => dated.push((release, published)),
                None if self.registry == Registry::PyPi => {
                    return Err(SourceError::Unreadable {
                        what: self.registry.versions(),
                        reason: format!(
                            "it gives no upload time for {}, which herald reads as when the version was published; the index must serve the Simple API's JSON at 1.1 or later (PEP 700)",
                            release.version()
                        ),
                    });
                }
                None => {}
            }
        }
        let newest = since.max(dated.first().map(|(_, published)| *published));
        let events = dated
            .into_iter()
            .enumerate()
            .filter(|(at, (_, published))| {
                *at < self.reading.page || since.is_some_and(|since| *published >= since)
            })
            .map(|(_, (release, published))| self.event(package, release, published))
            .collect::<Result<Vec<Event>, SourceError>>()?;
        Ok(Polled {
            events,
            etag: releases.etag().map(ToOwned::to_owned),
            last_modified: releases.last_modified().map(ToOwned::to_owned),
            reached: newest
                .map(|newest| BTreeMap::from([(Signal::Package.name().to_owned(), newest)]))
                .unwrap_or_default(),
            ..Polled::default()
        })
    }

    fn event(
        &self,
        package: &lunarlight_registry::Package,
        release: &Release,
        published: Timestamp,
    ) -> Result<Event, SourceError> {
        let version = release.version();
        let project = self.project();
        let links = package
            .page(version)
            .map(|page| (RELEASE_LINK.to_owned(), page))
            .into_iter()
            .collect();
        let identity = match self.registry {
            Registry::DockerHub => format!(
                "{}/{}/{version}",
                docker_hub::REGISTRY,
                self.name.to_ascii_lowercase(),
            ),
            Registry::PyPi => format!(
                "{}/{}/{version}",
                self.registry.kind(),
                normalized_project(&self.name),
            ),
            _ => format!("{}/{}/{version}", self.registry.kind(), self.name),
        };
        let prerelease = match self.registry {
            Registry::PyPi => pep440_prerelease(version),
            _ => prerelease_version(version),
        };
        let draft = Draft {
            identity,
            kind: Kind::PACKAGE_VERSION,
            project: project.to_owned(),
            title: format!("{project} {version}"),
            attributes: versioned(version.to_owned(), prerelease),
            body: String::new(),
            links,
            occurred: published,
        };
        let fixed = self.registry != Registry::DockerHub;
        Event::normalise(draft)
            .map(|event| event.from_origin(self.origin()))
            .map(|event| if fixed { event.at_fixed_time() } else { event })
            .map_err(uneventful(self.registry.versions()))
    }
}

/// Why a version, one of what `what` names, makes no event, as the problem it
/// is given says.
pub(crate) fn uneventful(what: &'static str) -> impl Fn(Problem) -> SourceError {
    move |problem| SourceError::Invalid { what, problem }
}
