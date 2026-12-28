//! A registry as a source reaches it: where it asks, whom it trusts, and
//! how it is read.

use herald_core::itself::USER_AGENT;
use herald_core::{Address, Glob, Visibility, web_url};
use lunarlight_http::{DynHttp, MediaReading};
use lunarlight_oci::{
    Answering, Credentials, EntryReading, Kind, Limits, Listing, PageBy, Registry,
};
use lunarlight_secret::Secret;

use super::failure::{AUTH, BLOBS, Failure, REFUSED, REGISTRY, found};
use super::{GHCR, GHCR_BLOBS, LISTED_PAGE, MOST_TAGS, wire};
use crate::Reading;

/// The scope of a token that reads the catalog.
const CATALOG_SCOPE: &str = "registry:catalog:*";

/// A registry as a source reaches it: where it asks, who may hand out its
/// tokens and serve its blobs, and how it reads.
#[derive(Debug)]
pub struct Reached {
    /// The registry's base URL.
    pub registry: String,
    /// The one other origin whose token service it trusts, where there is
    /// one.
    pub auth: Option<String>,
    /// The origins a config blob may be redirected to.
    pub blobs: Vec<String>,
    /// Every base URL it asks, the registry's first, where it asks more
    /// than the registry.
    pub bases: Vec<String>,
    /// The registry's name in each tag's identity.
    pub name: String,
    /// Whether the registry is Docker Hub's.
    pub docker_hub: bool,
    /// The account and token it is asked with, where it is given one.
    pub credentials: Option<(String, Secret<String>)>,
    /// How a poll reads.
    pub reading: Reading,
    /// How many entries one page of a listing asks for.
    pub listed_page: usize,
    /// The most tags a repository's listing reads.
    pub most_tags: usize,
    /// The tags that move.
    pub moving: Vec<Glob>,
    /// Who may see its repositories.
    pub visibility: Visibility,
    /// How many of the newest tags a first poll announces.
    pub backfill: usize,
}

/// The origin of `url`, where it is a web address naming no user.
#[must_use]
pub fn origin_of(url: &str) -> Option<String> {
    Address::parse(url)
        .filter(|address| web_url(url) && !address.names_a_user())
        .map(|address| address.origin())
}

/// What a source names of a registry it reaches.
#[derive(Debug)]
pub struct Reach {
    /// The registry's base URL.
    pub registry: String,
    /// The base URL of the one other origin whose token service it trusts,
    /// where there is one.
    pub auth: Option<String>,
    /// The base URLs of the origins a config blob may be redirected to.
    pub blobs: Vec<String>,
    /// The registry's name in each tag's identity.
    pub name: String,
    /// Whether the registry is Docker Hub's.
    pub docker_hub: bool,
    /// The account its token belongs to, where it is given one.
    pub username: Option<String>,
    /// How a poll reads.
    pub reading: Reading,
    /// How many entries one page of a listing asks for.
    pub listed_page: usize,
    /// The most tags a repository's listing reads.
    pub most_tags: usize,
    /// The tags that move.
    pub moving: Vec<Glob>,
    /// Who may see its repositories.
    pub visibility: Visibility,
    /// How many of the newest tags a first poll announces.
    pub backfill: usize,
}

impl Reached {
    /// The registry `reach` names, asked with `token` where it names a
    /// username.
    #[must_use]
    pub fn new(reach: Reach, token: Option<Secret<String>>) -> Self {
        let registry = reach.registry.trim_end_matches('/').to_owned();
        let auth = reach.auth.map(|auth| auth.trim_end_matches('/').to_owned());
        let mut bases = vec![registry.clone()];
        bases.extend(auth.iter().cloned());
        bases.extend(
            reach
                .blobs
                .iter()
                .map(|blob| blob.trim_end_matches('/').to_owned()),
        );
        Self {
            auth: auth.as_deref().and_then(origin_of),
            blobs: reach
                .blobs
                .iter()
                .filter_map(|blob| origin_of(blob))
                .collect(),
            bases: if bases.len() > 1 { bases } else { Vec::new() },
            registry,
            name: reach.name,
            docker_hub: reach.docker_hub,
            credentials: reach.username.zip(token),
            reading: reach.reading,
            listed_page: reach.listed_page,
            most_tags: reach.most_tags,
            moving: reach.moving,
            visibility: reach.visibility,
            backfill: reach.backfill,
        }
    }

    /// The registry whose base URL is `registry`, read by a source that
    /// names its images, asked with `credentials`, a username and token,
    /// where it is given them and with no credential otherwise: every tag
    /// read, none moving, and GitHub's blob host trusted beside ghcr.io.
    #[must_use]
    pub fn naming(registry: &str, credentials: Option<(String, Secret<String>)>) -> Self {
        let host = Address::parse(registry)
            .map(|address| address.authority())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let blobs: &[&str] = if host == GHCR { GHCR_BLOBS } else { &[] };
        Self::new(
            Reach {
                registry: registry.to_owned(),
                auth: None,
                blobs: blobs.iter().map(|&blob| blob.to_owned()).collect(),
                name: host,
                docker_hub: false,
                username: credentials.as_ref().map(|(username, _)| username.clone()),
                reading: Reading::of(None, Some(MOST_TAGS), None, crate::PARSE_LIMIT),
                listed_page: LISTED_PAGE,
                most_tags: MOST_TAGS.get(),
                moving: Vec::new(),
                visibility: Visibility::Public,
                backfill: 0,
            },
            credentials.map(|(_, token)| token),
        )
    }

    /// Every base URL it asks: the registry's, its token service's and
    /// its blobs' hosts.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        if self.bases.is_empty() {
            vec![self.registry.clone()]
        } else {
            self.bases.clone()
        }
    }

    /// The key that names whom `url` is asked of: the registry, the other
    /// origin its tokens come from, or one its blobs are redirected to.
    pub(super) fn party(&self, url: &str) -> &'static str {
        match origin_of(url) {
            origin if origin == origin_of(&self.registry) => REGISTRY,
            origin if origin == self.auth => AUTH,
            _ => BLOBS,
        }
    }

    /// The registry as Lunarlight asks it: a token of the scope its
    /// challenge names alone, an answer no new token would change taken as
    /// it is, a listing paged by its last entry, and what some registries
    /// leave out of a manifest forgiven.
    ///
    /// # Errors
    ///
    /// Where its address, or an origin it trusts, is none a registry is
    /// asked at, and where HTTP Basic carries no such username or token.
    pub(super) fn registry(&self, most_listed: usize) -> Result<Registry, Failure> {
        let parse = self.reading.parse;
        let unaddressed = || Failure::at(REGISTRY, UNADDRESSED);
        let registry = registry_at(&self.registry)
            .ok_or_else(unaddressed)?
            .trusting(&self.auth)
            .and_then(|registry| registry.redirecting(&self.blobs))
            .map_err(|_| unaddressed())?
            .identified(USER_AGENT)
            .limits(
                Limits::new()
                    .manifest(parse)
                    .manifest_cap_lifted()
                    .page_bytes(parse)
                    .blob(parse)
                    .page(self.listed_page)
                    .tags(self.most_tags)
                    .repositories(most_listed),
            )
            .entries(EntryReading::Lenient)
            .media(MediaReading::Lenient)
            .page_by(PageBy::Last)
            .answering(
                Answering::new()
                    .challenge_scope()
                    .hand_back_unchallenged()
                    .hand_back_forbidden(),
            );
        match &self.credentials {
            Some((username, token)) => Credentials::new(username, token)
                .map(|credentials| registry.credentials(credentials))
                .map_err(|_| Failure::at(REFUSED, UNCARRIED)),
            None => Ok(registry),
        }
    }

    /// Every repository its catalog names, at most `most`, asked through
    /// `http`, those whose name no registry takes passed over.
    ///
    /// # Errors
    ///
    /// Where the catalog names more, names one twice, or cannot be read.
    pub async fn catalog(
        &self,
        http: &dyn DynHttp,
        most: usize,
    ) -> Result<Listing<String>, Uncatalogued> {
        let catalog = self.registry(most)?.catalog();
        match found(self, http, Ok(catalog)).await {
            Ok(Some(listing)) => Ok(listing),
            Ok(None) => Err(Failure::missing("catalog", wire::CATALOG).into()),
            Err(stopped) => Err(match stopped.error.reason() {
                Kind::TooMany => Uncatalogued::Over,
                Kind::Repeated => Failure::at(
                    "catalog",
                    "the registry's catalog names a repository twice; it does not page its catalog by last",
                )
                .into(),
                _ => stopped
                    .failure("catalog", wire::CATALOG, CATALOG_SCOPE)
                    .into(),
            }),
        }
    }

    /// The first repository its catalog names, asked through `http`; none
    /// where it names none or cannot be listed.
    pub async fn first_catalogued(&self, http: &dyn DynHttp) -> Option<String> {
        let catalog = self.registry(usize::MAX).ok()?.catalog().first_page(1);
        let listing = found(self, http, Ok(catalog)).await.ok()??;
        listing.into_entries().into_iter().next()
    }
}

/// Why a registry's catalog was not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uncatalogued {
    /// It names more repositories than are read.
    Over,
    /// The listing failed.
    Failed(Failure),
}

impl From<Failure> for Uncatalogued {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

/// Why a registry at an address no request goes to is not asked.
const UNADDRESSED: &str = "it is not the address of a registry: a web address that names no user, no query and no fragment";

/// Why a username or a token HTTP Basic cannot carry is not sent.
const UNCARRIED: &str = "the username holds a ':', or it or the token a control character, which HTTP Basic cannot carry; correct username or token";

/// The registry whose API is under `base`, where that is an address a
/// registry is asked at: a web address that names no user, no query and no
/// fragment, its path one a request carries as it is.
#[must_use]
pub fn registry_at(base: &str) -> Option<Registry> {
    Address::parse(base)
        .filter(|_| web_url(base))
        .and_then(|address| Registry::under(address.written()).ok())
}
