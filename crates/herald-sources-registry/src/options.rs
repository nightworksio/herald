use std::num::NonZeroUsize;

use herald_core::{Duration, SecretRef, Size, web_url};
use herald_wire::Reading;
use lunarlight_registry::TagOrder;

use crate::Registry;
use crate::asked::based;

mod namespace;
mod unpublished;

pub use namespace::{Declared, VendorListing};
pub use unpublished::Unpublished;
pub(crate) use unpublished::{Named, unpublished_check, unseen, waiting, waits};

/// How Docker Hub lists a repository's tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
pub enum TagOrdering {
    /// The most recently pushed first.
    #[default]
    #[serde(rename = "last_updated")]
    LastUpdated,
    /// By name.
    #[serde(rename = "name")]
    Name,
}

impl From<TagOrdering> for TagOrder {
    fn from(ordering: TagOrdering) -> Self {
        match ordering {
            TagOrdering::LastUpdated => Self::LastUpdated,
            TagOrdering::Name => Self::Name,
        }
    }
}

/// A registry source's options in `herald.toml` (ADR-0006).
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RegistryOptions {
    /// The package, as the registry names it: `vendor/name` on Packagist,
    /// a crate's name, an npm package's name such as `@scope/name`, a
    /// Docker Hub repository such as `library/caddy`, where an official
    /// image may leave out `library/`, or a PyPI project's name.
    #[schemars(example = "vendor/name")]
    pub package: Option<String>,
    /// The npm scope whose packages the source takes, each polled on its
    /// own, such as `@acme`; exclusive with `package`.
    #[schemars(example = "@acme")]
    pub scope: Option<String>,
    /// The Packagist vendor whose packages the source takes, each polled
    /// on its own; exclusive with `package`.
    pub vendor: Option<String>,
    /// The crates.io owner whose crates the source takes, each polled on
    /// its own, as crates.io writes owners: `user:<login>` or
    /// `team:github:<org>:<team>`; exclusive with `package`.
    #[schemars(example = "user:<login>")]
    pub owner: Option<String>,
    /// The Docker Hub namespace whose repositories the source takes, each
    /// polled on its own; exclusive with `package`.
    pub namespace: Option<String>,
    /// Globs of the package names a namespace source takes; every name
    /// where empty.
    #[serde(default)]
    pub include: Vec<String>,
    /// Globs of the package names a namespace source leaves out, whatever
    /// `include` says.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// The most packages a namespace's listing reads before `include` and
    /// `exclude`; 10000 where absent. A namespace listing more is refused
    /// for the round.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub most_listed: Option<NonZeroUsize>,
    /// The most packages `include` and `exclude` may keep; 1000 where
    /// absent, and at most 100000. A namespace keeping more is refused for
    /// the round.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub most_members: Option<NonZeroUsize>,
    /// How long a package that left the namespace is kept, with its
    /// cursor, before it is forgotten; "30d" where absent.
    pub keep_members: Option<Duration>,
    /// How many packages one page of a namespace's listing asks for, where
    /// the registry pages it; the most it allows where absent.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub listed_page: Option<NonZeroUsize>,
    /// Who may see the source's packages, where a namespace's listing does
    /// not say: `public` declares them public. Where absent, they are
    /// public when the source has no token and private when it has one,
    /// which a token may read.
    pub visibility: Option<Declared>,
    /// Whether an npm scope source also takes the packages its
    /// organization owns outside the scope.
    #[serde(default)]
    pub unscoped: bool,
    /// How a Packagist vendor's packages are listed: `packagist`, through
    /// `/packages/list.json` at `listing_api`, where absent, or
    /// `composer`, through a Composer repository's `packages.json` at
    /// `api`.
    pub listing: Option<VendorListing>,
    /// The base URL serving Packagist's `/packages/list.json` for a vendor
    /// source; `https://packagist.org` where absent.
    pub listing_api: Option<String>,
    /// The registry's base URL, for a mirror or a private registry that
    /// answers as the public one does; the public registry's where absent.
    /// A Python index's is its Simple API's, such as
    /// `https://pypi.org/simple`.
    pub api: Option<String>,
    /// A token for a private package: npm's, sent as a bearer token;
    /// Private Packagist's Composer token, sent as HTTP Basic with the user
    /// `token`; a Docker Hub personal access token, exchanged with
    /// `username` for a bearer token; or a private Python index's, sent as
    /// HTTP Basic with `username`. crates.io takes none.
    pub token: Option<SecretRef>,
    /// The Docker Hub or private Python index account `token` belongs to.
    pub username: Option<String>,
    /// How Docker Hub lists a repository's tags for a poll:
    /// `last_updated`, the most recently pushed first, where unset, or
    /// `name`.
    pub ordering: Option<TagOrdering>,
    /// What a source naming one package does while the registry answers
    /// that it has no such package: `fail`, as on any other refusal, where
    /// absent, or `wait`, finding nothing yet for `unpublished_window` and
    /// announcing the package's first versions once they are published. A
    /// package the source has seen versions of fails once it is gone,
    /// either way.
    pub unpublished: Option<Unpublished>,
    /// How long `unpublished = "wait"` waits for the package's first
    /// version, from the poll that first finds it missing, before the poll
    /// fails; "30d" where absent, and at most "365d".
    pub unpublished_window: Option<Duration>,
    /// How many of the newest versions the first poll announces; none where
    /// absent (ADR-0003).
    #[serde(default)]
    pub backfill: usize,
    /// How many of the newest versions one page a poll reads asks for; 30
    /// where absent, and at most 100 on crates.io and Docker Hub.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub page: Option<NonZeroUsize>,
    /// The most pages of crates.io's or Docker Hub's versions one poll
    /// reads, a page after the first read only where the one before holds
    /// nothing the poll before had read; 4 where absent, and at most 16. A
    /// first poll reads one. A poll that stops there before it reaches
    /// what the poll before had read says so, and `herald status` and
    /// `herald doctor` name the source (ADR-0128).
    #[schemars(with = "Option<NonZeroUsize>")]
    pub pages: Option<NonZeroUsize>,
    /// How many identities the cursor remembers, newest first: where
    /// absent, 500, or on Docker Hub every tag one poll may list, `pages`
    /// times `page`, where that is more; and at least `page` and that many
    /// (ADR-0128).
    #[schemars(with = "Option<NonZeroUsize>")]
    pub remembered: Option<NonZeroUsize>,
    /// The most of an answer parsed; "4MiB", "16MiB" on Packagist and
    /// "32MiB" on npm and PyPI, where absent, and at most four times that.
    pub parse: Option<Size>,
}

impl RegistryOptions {
    /// Whether the options are sound for a source on `registry`.
    ///
    /// # Errors
    ///
    /// When `package` is not a name the registry gives a package, `page` is
    /// more than one page of the registry's holds, or `api` is not a web
    /// address on its own.
    pub fn check(&self, registry: Registry) -> Result<(), String> {
        self.namespace_check(registry)?;
        self.unpublished_check()?;
        if let Some(package) = self
            .package
            .as_ref()
            .filter(|package| !registry.writes_package(package))
        {
            return Err(format!(
                "\"{package}\" is not a package; give it as {}, of letters, digits, '.', '_' and '-'",
                registry.shape()
            ));
        }
        match (registry.names_its_account(), &self.username, &self.token) {
            (true, None, Some(_)) | (true, Some(_), None) => {
                return Err(match registry {
                    Registry::DockerHub => "Docker Hub exchanges a personal access token with its account's username; give both token and username",
                    _ => "a private Python index takes its token as HTTP Basic with the account's username; give both token and username",
                }
                .to_owned());
            }
            (false, Some(_), _) => {
                return Err(format!(
                    "the registry \"{}\" takes no username; remove username",
                    registry.kind()
                ));
            }
            _ => {}
        }
        if self.ordering.is_some() && registry != Registry::DockerHub {
            return Err(format!(
                "the registry \"{}\" lists versions in its own order; remove ordering",
                registry.kind()
            ));
        }
        if let Some(most) = registry
            .most_page()
            .filter(|most| self.page.is_some_and(|page| page.get() > *most))
        {
            return Err(format!(
                "page is at most {most} on crates.io and Docker Hub; lower it"
            ));
        }
        match &self.api {
            Some(api) if !web_url(api) => Err(format!(
                "{} is not a web address; give the registry's base URL, such as https://registry.example",
                herald_core::quoted_url(api)
            )),
            Some(api) if based(registry, api).is_none() => Err(
                "api holds a user, a query or a fragment; give the registry's base URL alone, such as https://registry.example".to_owned(),
            ),
            _ => self.reading(registry).check(registry.most_answer()),
        }
    }

    /// The base URL the package on `registry` is asked below.
    pub(crate) fn base(&self, registry: Registry) -> String {
        self.api
            .as_deref()
            .unwrap_or(registry.public_api())
            .trim_end_matches('/')
            .to_owned()
    }

    /// How a poll of the package on `registry` reads, its cursor
    /// remembering every tag one poll may list on Docker Hub, as a tag is
    /// told by its identity alone (ADR-0128).
    #[must_use]
    pub fn reading(&self, registry: Registry) -> Reading {
        let reading = Reading::of(
            self.page,
            self.remembered,
            self.parse,
            registry.most_answer(),
        )
        .paging(self.pages);
        let listings = usize::from(registry == Registry::DockerHub);
        reading.listing(reading.reach(listings, 0), self.remembered)
    }
}
