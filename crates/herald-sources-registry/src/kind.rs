use std::num::NonZeroUsize;
use std::sync::Arc;

use herald_core::{Cursor, Kind, Polled, SecretRef, Signal, Visibility, status};
use herald_kinds::{
    Bound, Credential, Fault, Host, Permit, Poll, Polling, Probed, Remembers, Source, SourceConfig,
    SourceKind, Unpolled,
};
use herald_ports::{Boxed, DynHttp, Erased, Http as _, HttpError, Response, Secret};
use herald_wire::back::{Back, Before, Held, Next, Page, Reach, read};
use jiff::{SignedDuration, Timestamp};

use crate::namespace::Namespaced;
use crate::{Lister, Package, Registry, RegistryOptions, docker_hub};

/// A package's versions on a registry: the registry, and the options its
/// table reads into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySource {
    /// The registry.
    pub registry: Registry,
    /// The options its table reads into.
    pub options: RegistryOptions,
    /// The keys of its table the store lowered for its cursor to fit its
    /// records, once fitted (ADR-0042).
    pub fitted: Option<&'static [&'static str]>,
}

impl RegistrySource {
    fn checked(registry: Registry, options: RegistryOptions) -> Result<Self, Fault> {
        if options.token.is_some() && !registry.takes_token() {
            return Err(Fault::at(
                "token",
                format!(
                    "the registry \"{}\" takes no token; remove token",
                    registry.kind()
                ),
            ));
        }
        options
            .check(registry)
            .map(|()| Self {
                registry,
                options,
                fitted: None,
            })
            .map_err(Fault::here)
    }
}

macro_rules! registry_kind {
    ($kind:ident, $registry:expr, $what:literal, $description:literal, $declared:ident) => {
        #[doc = concat!($what, ", as a kind of source.")]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $kind {}

        impl SourceKind for $kind {
            const NAME: &str = $registry.kind();
            const DESCRIPTION: &str = $description;
            const PERMITS: &[Permit] = crate::$declared::PERMITS;
            const HOSTS: &[Host] = crate::$declared::HOSTS;
            const CARRIES: &[&str] = crate::$declared::CARRIES;

            type File = RegistryOptions;
            type Options = RegistrySource;

            fn checked(file: RegistryOptions) -> Result<RegistrySource, Fault> {
                RegistrySource::checked($registry, file)
            }
        }
    };
}

registry_kind!(
    PackagistKind,
    Registry::Packagist,
    "Packagist",
    "A package's versions on Packagist.",
    packagist
);
registry_kind!(
    CratesIoKind,
    Registry::CratesIo,
    "crates.io",
    "A crate's versions on crates.io.",
    crates_io
);
registry_kind!(
    NpmKind,
    Registry::Npm,
    "The npm registry",
    "A package's versions on the npm registry.",
    npm
);
registry_kind!(
    DockerHubKind,
    Registry::DockerHub,
    "Docker Hub",
    "A repository's tags on Docker Hub.",
    docker_hub
);
registry_kind!(
    PyPiKind,
    Registry::PyPi,
    "PyPI",
    "A project's versions on PyPI, or on any Python index serving the Simple API.",
    pypi
);

impl SourceConfig for RegistrySource {
    fn kind(&self) -> &'static str {
        self.registry.kind()
    }

    fn token(&self) -> Option<&SecretRef> {
        self.options.token.as_ref()
    }

    fn remembers(&self, _peers: usize) -> Option<Remembers> {
        let options = &self.options;
        let bound = if self.fitted.is_some() {
            Bound::Fitted
        } else if options.remembered.is_some() {
            Bound::Named
        } else {
            Bound::Default
        };
        (self.registry == Registry::DockerHub).then(|| Remembers {
            identities: options.reading(self.registry).remembered,
            each: docker_hub::REGISTRY.len() + 1 + Remembers::PATH + 1 + Remembers::NAME,
            key: "remembered",
            bound,
            per: 1,
            beside: 0,
            besides: self.fitted.unwrap_or(herald_wire::lowered([
                options.pages.is_none(),
                options.page.is_none(),
            ])),
            every: false,
        })
    }

    fn fitted(&self, most: usize, peers: usize) -> Option<Source> {
        let options = &self.options;
        if options.remembered.is_some() {
            return None;
        }
        let (reading, lowered) = options.reading(self.registry).fitted(
            self.remembers(peers)?.fitting(most),
            (options.pages.is_none(), options.page.is_none()),
            (1, 0),
        )?;
        let options = RegistryOptions {
            pages: NonZeroUsize::new(reading.pages)
                .filter(|_| lowered[0])
                .or(options.pages),
            page: NonZeroUsize::new(reading.page)
                .filter(|_| lowered[1])
                .or(options.page),
            remembered: NonZeroUsize::new(reading.remembered),
            ..options.clone()
        };
        options.check(self.registry).ok()?;
        Some(Source::new(Self {
            registry: self.registry,
            options,
            fitted: Some(herald_wire::lowered(lowered)),
        }))
    }

    fn kinds(&self) -> Vec<Kind> {
        vec![Kind::PACKAGE_VERSION]
    }

    fn backfill(&self) -> usize {
        self.options.backfill
    }

    fn moving_tags(&self) -> bool {
        self.registry.moving_tags()
    }

    fn notes(&self) -> Vec<&'static str> {
        let anonymous = self.registry == Registry::DockerHub
            && self.options.namespace_of(self.registry).is_some()
            && self.options.token.is_none();
        if anonymous {
            vec![docker_hub::ANONYMOUS_NOTE]
        } else {
            Vec::new()
        }
    }

    fn origins(&self) -> bool {
        true
    }

    fn unlisted(&self) -> bool {
        self.options.visibility() != Visibility::Public
            || (self.options.namespace_of(self.registry).is_some()
                && self.registry.lister().is_some_and(Lister::lists_visibility)
                && self.options.token.is_some())
    }

    fn projects(&self) -> Vec<String> {
        self.options
            .package
            .iter()
            .map(|name| {
                Package::new(self.registry, name, &self.options)
                    .project()
                    .to_owned()
            })
            .collect()
    }

    fn poller(&self, token: Option<Credential>, _: bool) -> Polling {
        let token = token.and_then(Credential::named);
        match (
            &self.options.package,
            self.registry
                .lister()
                .zip(self.options.namespace_of(self.registry)),
        ) {
            (None, Some((lister, namespace))) => Polling::Many(Arc::new(Namespaced::new(
                lister,
                namespace,
                &self.options,
                token,
            ))),
            (package, _) => Polling::One(Arc::new(Versions {
                package: Package::new(
                    self.registry,
                    package.as_deref().unwrap_or_default(),
                    &self.options,
                ),
                token,
                waits: self.options.waits(),
            })),
        }
    }
}

/// A package's versions, polled with the token the config names, waiting
/// for its first version where `waits` gives how long (ADR-0122).
#[derive(Debug)]
pub(crate) struct Versions {
    pub(crate) package: Package,
    pub(crate) token: Option<Secret>,
    pub(crate) waits: Option<SignedDuration>,
}

impl Poll for Versions {
    fn api(&self) -> &str {
        self.package.api()
    }

    fn remembered(&self) -> usize {
        self.package.reading().remembered
    }

    fn unpublished_window(&self) -> Option<SignedDuration> {
        self.waits
    }

    fn polled<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        cursor: Option<&'a Cursor>,
        now: Timestamp,
    ) -> Boxed<'a, Result<Option<Polled>, Unpolled>> {
        Box::pin(async move {
            let package = &self.package;
            let ((answer, url), bearer) = self.answer(http, cursor).await?;
            if Registry::unchanged(&answer) {
                return Ok(None);
            }
            if let Some(window) = self.waits.filter(|_| unpublished(&answer, cursor)) {
                return self.waiting(window, cursor, now).map(Some);
            }
            let since =
                cursor.and_then(|cursor| cursor.reached.get(Signal::Package.name()).copied());
            let reading = package.reading();
            let stamp = package.stamp();
            let reach = Reach {
                before: Before::Dated(since),
                pages: reading.pages,
            };
            let next = |(page, _): Page<'_>, _: &Held, _: usize| -> Result<Next, Unpolled> {
                Ok(package.next(page, bearer.as_ref()))
            };
            let held = |page: &Response| {
                stamp.and_then(|stamp| Held::dated((stamp, reading.parse), &page.body))
            };
            let answered = |sent: Result<Response, HttpError>| sent.map_err(Unpolled::unreachable);
            let first = ((answer, url), reach);
            let pages = read(&Erased(http), first, &next, &held, &answered).await?;
            package
                .versions(&pages, since)
                .map(Some)
                .map_err(Unpolled::unread)
        })
    }

    fn probed<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Vec<Probed>> {
        Box::pin(self.check(http))
    }
}

/// Whether `answer` says the registry has no such package, of which
/// `cursor` has seen no version.
fn unpublished(answer: &Response, cursor: Option<&Cursor>) -> bool {
    answer.status == status::NOT_FOUND && crate::options::unseen(cursor)
}

impl Versions {
    /// The registry's answer through `http` to the request for the
    /// package's versions since `cursor`, with the URL it was asked at,
    /// asked with the bearer token its token is exchanged for where the
    /// registry exchanges one, and that token.
    async fn answer(
        &self,
        http: &dyn DynHttp,
        cursor: Option<&Cursor>,
    ) -> Result<((Response, String), Option<Secret>), Unpolled> {
        let bearer = bearer(&self.package, http, self.token.as_ref()).await?;
        let request = self.package.versions_request(cursor, bearer.as_ref());
        let url = request.url.expose();
        let answer = Erased(http)
            .send(request)
            .await
            .map_err(Unpolled::unreachable)?;
        Ok(((answer, url), bearer))
    }

    /// What a poll at `now` finds of a package the registry does not have
    /// yet: nothing, marked with when a poll first found it missing, until
    /// `window` from then has passed, and then a failure.
    fn waiting(
        &self,
        window: SignedDuration,
        cursor: Option<&Cursor>,
        now: Timestamp,
    ) -> Result<Polled, Unpolled> {
        crate::options::waiting(window, cursor, now).map_err(|since| {
            Unpolled::answered(
                status::NOT_FOUND,
                format!(
                    "{} has had no package {} since {since}, past unpublished_window, {}; check package, or raise unpublished_window",
                    self.package.registry().kind(),
                    self.package.name(),
                    herald_core::Duration(window).written()
                ),
            )
        })
    }

    /// What reading the package's versions through `http` finds wrong: a
    /// package the registry does not have, which a source waiting for its
    /// first version is told of as a note.
    async fn check(&self, http: &dyn DynHttp) -> Vec<Probed> {
        let answer = match self.answer(http, None).await {
            Ok(((answer, _), _)) => answer,
            Err(unpolled) => {
                return vec![Probed::gap("package", unpolled.into_reason())];
            }
        };
        if answer.status == status::NOT_FOUND {
            let registry = self.package.registry().kind();
            let name = self.package.name();
            return vec![match self.waits {
                Some(window) => Probed::note(
                    "unpublished",
                    format!(
                        "{registry} has no package {name} yet; the source waits for its first version up to {} from the poll that first finds it missing",
                        herald_core::Duration(window).written()
                    ),
                ),
                None => Probed::gap(
                    "package",
                    format!(
                        "{registry} has no package {name}; check package, or set unpublished = \"wait\" where its first version is still to come"
                    ),
                ),
            }];
        }
        match self.package.versions(&Back::alone(answer), None) {
            Ok(_) => Vec::new(),
            Err(error) => vec![Probed::gap("package", error.to_string())],
        }
    }
}

/// The token `package` is asked with through `http`: the bearer token
/// `token` is exchanged for, where the registry exchanges one, and `token`
/// itself otherwise.
pub(crate) async fn bearer(
    package: &Package,
    http: &dyn DynHttp,
    token: Option<&Secret>,
) -> Result<Option<Secret>, Unpolled> {
    let Some((token, request)) =
        token.and_then(|token| package.token_request(token).map(|request| (token, request)))
    else {
        return Ok(token.cloned());
    };
    let answer = Erased(http)
        .send(request)
        .await
        .map_err(Unpolled::unreachable)?;
    package
        .exchanged(token, &answer)
        .map(Some)
        .map_err(|error| Unpolled::answered(answer.status, error))
}

#[cfg(test)]
mod tests;
