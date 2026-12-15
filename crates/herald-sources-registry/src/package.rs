use std::collections::BTreeMap;
use std::collections::BTreeSet;

use herald_core::itself::USER_AGENT;
use herald_core::{
    Address, Cursor, Draft, Event, Kind, Origin, Polled, RELEASE_LINK, Signal, Visibility,
    path_of_names, pep440_prerelease, prerelease_version, versioned,
};
use herald_core::{media, status};
use herald_ports::{Answered as _, Asking as _};
use herald_wire::back::{Back, Next, Stamp};
use herald_wire::{Reading, SourceError, answered};
use jiff::Timestamp;
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};

use crate::options::{CratesOwner, RegistryOptions, TagOrdering};
use crate::{crates_io, docker_hub, npm, packagist, pypi};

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

/// The most packages one page of crates.io's and Docker Hub's namespace
/// listings holds.
const LISTED_PAGE: usize = 100;

/// How a registry is asked, and what its answer is called in an error.
pub(crate) struct Api {
    /// The base URL of the public registry.
    pub(crate) url: &'static str,
    /// The most bytes its answer may hold.
    pub(crate) limit: usize,
    /// What its answer is called.
    pub(crate) versions: &'static str,
}

/// A version, as a registry describes it.
pub(crate) struct RegistryVersion {
    pub(crate) version: String,
    pub(crate) published: Timestamp,
}

/// One package on one registry, whose versions are asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    registry: Registry,
    api: String,
    name: String,
    reading: Reading,
    username: Option<String>,
    ordering: TagOrdering,
    visibility: Visibility,
}

impl Registry {
    /// How many names a package's name holds on the registry.
    #[must_use]
    pub const fn names(self) -> std::ops::RangeInclusive<usize> {
        match self {
            Self::Packagist => 2..=2,
            Self::CratesIo | Self::Npm | Self::PyPi => 1..=1,
            Self::DockerHub => 1..=2,
        }
    }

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

    pub(crate) const fn api(self) -> &'static Api {
        match self {
            Self::Packagist => &packagist::API,
            Self::CratesIo => &crates_io::API,
            Self::Npm => &npm::API,
            Self::DockerHub => &docker_hub::API,
            Self::PyPi => &pypi::API,
        }
    }

    /// Whether `package` is written as the registry names a package: of
    /// letters, digits, '.', '_' and '-', in as many names as it takes,
    /// npm's scoped packages as `@scope/name`, and a PyPI project's name
    /// beginning and ending with a letter or digit.
    #[must_use]
    pub fn writes_package(self, package: &str) -> bool {
        match (self, package.strip_prefix('@')) {
            (Self::Npm, Some(scoped)) => path_of_names(scoped, 2..=2),
            (Self::PyPi, _) => pypi::writes(package),
            _ => path_of_names(package, self.names()),
        }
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

    /// Whether the registry's answer to [`Package::versions_request`] says
    /// nothing changed since the cursor's validators.
    #[must_use]
    pub fn unchanged(response: &Response) -> bool {
        response.status == status::NOT_MODIFIED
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
            Self::Packagist => packagist::VENDOR,
            Self::CratesIo => crates_io::CRATES,
            Self::Npm => npm::ORG,
            Self::DockerHub => docker_hub::REPOSITORIES,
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
        match self {
            Self::CratesIo => CratesOwner::of(namespace).is_some(),
            Self::Npm => namespace
                .strip_prefix('@')
                .is_some_and(|scope| path_of_names(scope, 1..=1)),
            Self::Packagist | Self::DockerHub => path_of_names(namespace, 1..=1),
        }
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
            Self::CratesIo | Self::DockerHub => LISTED_PAGE,
            Self::Npm | Self::Packagist => usize::MAX,
        }
    }
}

impl Package {
    /// The package `name` on `registry`, asked as `options` say.
    #[must_use]
    pub fn new(registry: Registry, name: &str, options: &RegistryOptions) -> Self {
        let name = match registry {
            Registry::DockerHub if !name.contains('/') => {
                format!("{}/{name}", docker_hub::OFFICIAL)
            }
            _ => name.to_owned(),
        };
        Self {
            registry,
            api: options
                .api
                .as_deref()
                .unwrap_or(registry.api().url)
                .trim_end_matches('/')
                .to_owned(),
            name,
            reading: options.reading(registry),
            username: options.username.clone(),
            ordering: options.ordering.unwrap_or_default(),
            visibility: options.visibility(),
        }
    }

    /// The request that exchanges `token` for the short-lived bearer token
    /// the registry's API takes, where the registry exchanges one: Docker
    /// Hub's, sent with the account's username in a sealed body.
    #[must_use]
    pub fn token_request(&self, token: &Secret<String>) -> Option<Request> {
        let username = self.username.as_deref()?;
        self.registry.exchanges_its_token().then(|| {
            let body = serde_json::json!({ "identifier": username, "secret": token.expose() });
            herald_ports::request(
                Method::Post,
                SecretText::plain(format!("{}/auth/token", self.api)),
            )
            .at_most(docker_hub::TOKEN_ANSWER)
            .header("Content-Type", SecretText::plain(media::JSON))
            .identified(USER_AGENT)
            .sealed_body(body.to_string())
        })
    }

    /// The bearer token the registry answered `response` with, named as
    /// `token`, the secret it was exchanged for.
    ///
    /// # Errors
    ///
    /// When the registry refused the exchange or answered no token.
    pub fn exchanged(
        &self,
        token: &Secret<String>,
        response: &Response,
    ) -> Result<Secret<String>, SourceError> {
        docker_hub::exchanged(response)
            .map(|access| Secret::named_if(token.name(), access))
            .ok_or_else(|| SourceError::Unreadable {
                what: "Docker Hub's access token",
                reason: format!(
                    "Docker Hub answered {} to the exchange of {}; check the username and that the token may read the repository",
                    response.status,
                    token.name().unwrap_or_default()
                ),
            })
    }

    /// How a poll of it reads.
    #[must_use]
    pub const fn reading(&self) -> Reading {
        self.reading
    }

    /// The registry.
    #[must_use]
    pub const fn registry(&self) -> Registry {
        self.registry
    }

    /// The base URL of everything it asks.
    #[must_use]
    pub fn api(&self) -> &str {
        &self.api
    }

    /// The package's name, as the registry names it.
    #[must_use]
    pub fn name(&self) -> &str {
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
        let owner = match self.registry {
            Registry::DockerHub => docker_hub::namespace(&self.name),
            Registry::PyPi => "",
            Registry::Packagist | Registry::CratesIo | Registry::Npm => self
                .name
                .rsplit_once('/')
                .map_or("", |(owner, _)| owner.trim_start_matches('@')),
        };
        let host = Address::parse(&self.api)
            .as_ref()
            .map(Address::authority)
            .unwrap_or_default();
        Origin {
            visibility: self.visibility,
            ..Origin::of_package(self.registry.kind(), &host, owner, &self.name)
        }
    }

    fn public(&self) -> bool {
        self.api == self.registry.api().url
    }

    /// `request` authorised by `token` as the registry takes it: as HTTP Basic
    /// with the user `token` on Packagist, as Private Packagist takes it,
    /// and with `username` on a Python index, and as a bearer token
    /// elsewhere.
    pub(crate) fn authorised(&self, request: Request, token: &Secret<String>) -> Request {
        let basic = |user: &str| {
            SecretText::plain("Basic ").and_secret(Secret::named_if(
                token.name(),
                herald_core::basic(user, token.expose()),
            ))
        };
        match self.registry {
            Registry::Packagist => request.header("Authorization", basic("token")),
            Registry::PyPi => request.header(
                "Authorization",
                basic(self.username.as_deref().unwrap_or_default()),
            ),
            _ => request.bearing(token.clone()),
        }
    }

    /// The request for `url`, accepting what the registry answers in and
    /// carrying `token` where the registry takes one.
    fn get(&self, url: String, token: Option<&Secret<String>>) -> Request {
        let accepted = match self.registry {
            Registry::PyPi => pypi::SIMPLE_JSON,
            _ => media::JSON,
        };
        let request = herald_ports::request(Method::Get, SecretText::plain(url))
            .at_most(self.reading.parse)
            .accepting(accepted)
            .identified(USER_AGENT);
        match token.filter(|_| self.registry.takes_token()) {
            Some(token) => self.authorised(request, token),
            None => request,
        }
    }

    /// The request for the newest versions, conditional on the validators
    /// `cursor` holds, carrying `token` where the registry takes one.
    #[must_use]
    pub fn versions_request(
        &self,
        cursor: Option<&Cursor>,
        token: Option<&Secret<String>>,
    ) -> Request {
        let path = match self.registry {
            Registry::Packagist => packagist::path(&self.name),
            Registry::CratesIo => crates_io::path(&self.name, self.reading.page),
            Registry::Npm => npm::path(&self.name),
            Registry::DockerHub => docker_hub::path(&self.name, self.reading.page, self.ordering),
            Registry::PyPi => pypi::path(&self.name),
        };
        self.get(format!("{}{path}", self.api), token).conditional(
            cursor.and_then(|cursor| cursor.etag.as_deref()),
            cursor.and_then(|cursor| cursor.last_modified.as_deref()),
        )
    }

    /// Where a page of the versions writes when each was made, as the
    /// listing orders them: on crates.io, listed by date, and on Docker
    /// Hub, listed the most recently pushed first. None where the registry
    /// answers every version at once, or lists them by name (ADR-0128).
    #[must_use]
    pub const fn stamp(&self) -> Option<Stamp> {
        match (self.registry, self.ordering) {
            (Registry::CratesIo, _) => Some(crates_io::STAMP),
            (Registry::DockerHub, TagOrdering::LastUpdated) => Some(docker_hub::STAMP),
            (Registry::Packagist | Registry::Npm | Registry::PyPi, _)
            | (Registry::DockerHub, TagOrdering::Name) => None,
        }
    }

    /// The page of versions after `page`, asked with `token`: the one
    /// crates.io's `meta.next_page` or Docker Hub's `next` names, where it
    /// is under the registry's API (ADR-0128).
    #[must_use]
    pub fn next(&self, page: &Response, token: Option<&Secret<String>>) -> Next {
        let url = match self.registry {
            Registry::CratesIo => crates_io::next(&self.name, self.reading.parse, page.whole())
                .map(|path| format!("{}{path}", self.api)),
            Registry::DockerHub => docker_hub::next(self.reading.parse, page.whole()),
            Registry::Packagist | Registry::Npm | Registry::PyPi => None,
        };
        match url {
            None => Next::Ended,
            Some(url) if url.starts_with(&format!("{}/", self.api)) => {
                Next::Asked(self.get(url, token))
            }
            Some(_) => Next::Unasked,
        }
    }

    /// The newest versions on the pages `read` holds, the newest first:
    /// the newest page of them, and each published at or after `since`,
    /// when the newest the poll before read was (ADR-0128).
    ///
    /// # Errors
    ///
    /// When the registry did not answer with the package's versions, or one
    /// makes no event.
    pub fn versions(&self, read: &Back, since: Option<Timestamp>) -> Result<Polled, SourceError> {
        let api = self.registry.api();
        let mut found = Vec::new();
        for response in read.pages() {
            answered(api.versions, response)?;
            let body = response.whole();
            found.extend(match self.registry {
                Registry::Packagist => packagist::found(api, self.reading.parse, &self.name, body)?,
                Registry::CratesIo => crates_io::found(api, self.reading.parse, body)?,
                Registry::Npm => npm::found(api, self.reading.parse, body)?,
                Registry::DockerHub => docker_hub::found(api, self.reading.parse, body)?,
                Registry::PyPi => pypi::found(api, self.reading.parse, body)?,
            });
        }
        let mut listed = BTreeSet::new();
        found.retain(|found| listed.insert(found.version.clone()));
        found.sort_by_key(|found| std::cmp::Reverse(found.published));
        let newest = since.max(found.first().map(|found| found.published));
        let events = found
            .into_iter()
            .enumerate()
            .filter(|(at, found)| {
                *at < self.reading.page || since.is_some_and(|since| found.published >= since)
            })
            .map(|(_, found)| self.event(api.versions, found))
            .collect::<Result<Vec<Event>, SourceError>>()?;
        let kept = herald_wire::validators(read.first());
        Ok(Polled {
            events,
            etag: kept.etag,
            last_modified: kept.last_modified,
            reached: newest
                .map(|newest| BTreeMap::from([(Signal::Package.name().to_owned(), newest)]))
                .unwrap_or_default(),
            cut: read.cut,
            ..Polled::default()
        })
    }

    fn event(&self, what: &'static str, found: RegistryVersion) -> Result<Event, SourceError> {
        let project = self.project();
        let mut links = BTreeMap::new();
        if self.public() {
            let page = match self.registry {
                Registry::Packagist => packagist::page(&self.name, &found.version),
                Registry::CratesIo => crates_io::page(&self.name, &found.version),
                Registry::Npm => npm::page(&self.name, &found.version),
                Registry::DockerHub => docker_hub::page(&self.name, &found.version),
                Registry::PyPi => pypi::page(&self.name, &found.version),
            };
            links.insert(RELEASE_LINK.to_owned(), page);
        }
        let identity = match self.registry {
            Registry::DockerHub => format!(
                "{}/{}/{}",
                docker_hub::REGISTRY,
                self.name.to_ascii_lowercase(),
                found.version
            ),
            Registry::PyPi => format!(
                "{}/{}/{}",
                self.registry.kind(),
                pypi::normalized(&self.name),
                found.version
            ),
            _ => format!("{}/{}/{}", self.registry.kind(), self.name, found.version),
        };
        let title = format!("{project} {}", found.version);
        let prerelease = match self.registry {
            Registry::PyPi => pep440_prerelease(&found.version),
            _ => prerelease_version(&found.version),
        };
        let draft = Draft {
            identity,
            kind: Kind::PACKAGE_VERSION,
            project: project.to_owned(),
            title,
            attributes: versioned(found.version, prerelease),
            body: String::new(),
            links,
            occurred: found.published,
        };
        let fixed = self.registry != Registry::DockerHub;
        Event::normalise(draft)
            .map(|event| event.from_origin(self.origin()))
            .map(|event| if fixed { event.at_fixed_time() } else { event })
            .map_err(|problem| SourceError::Invalid { what, problem })
    }
}
