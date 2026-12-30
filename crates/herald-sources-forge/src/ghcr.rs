//! A GitHub owner's container images on its registry, each polled on its
//! own and announced as the project of the repository it is linked to, or
//! as its own name where it is linked to none (ADR-0040).

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};

use herald_core::{
    Cursor, Draft, Duration, Event, Glob, KEEP_MEMBERS, Kind, Listed, Listing, Owner, PACKAGE,
    PACKAGE_TYPE, Polled, ProjectName, RELEASE_LINK, Sandbox, SecretRef, Selection, Signal, Size,
    Visibility, api_url, path_of_names, prerelease_version, status, versioned,
};
use herald_kinds::{
    Bound, Call, Credential, Expand, Expanded, Fault, Host, Job, Permit, Poll, Polling, Remembers,
    Source, SourceConfig, SourceKind, Unlisted, Unpolled, When,
};
use herald_ports::{Answered as _, Answering as _, Boxed};
use herald_wire::{PARSE_LIMIT, Reading, SourceError};
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_secret::SecretText;
use serde::Deserialize;

use crate::declared::github::{PACKAGES_DOCUMENTED, PACKAGES_WHY};
use crate::forge::{OWNER, authorized, whole};
use crate::options::{
    MOST_PACKAGES, MOST_PACKAGES_ALLOWED, PackageVisibility, SourceOptions, registry_host,
};
use crate::owner::{GitHub, named, next};
use crate::packages::container;
use crate::paging::{Back, Before, Further, Held, Stamp, back, once};
use crate::{Forge, Token};

/// A `ghcr` source's options in `herald.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GhcrOptions {
    /// The GitHub organization or user whose container images the source
    /// takes.
    pub owner: String,
    /// A token that may read the owner's packages, which GitHub asks for
    /// even for public images.
    pub token: SecretRef,
    /// GitHub's REST API, for a GitHub Enterprise Server or a GHE.com
    /// tenant; `https://api.github.com` where absent.
    pub api: Option<String>,
    /// The registry's host the images are named on, in their identities;
    /// ghcr.io beside api.github.com, and `containers.<host>` beside a
    /// GitHub Enterprise Server or a GHE.com tenant, where absent.
    pub registry: Option<String>,
    /// Globs of the image names taken; every name where empty.
    #[serde(default)]
    pub include: Vec<String>,
    /// Globs of the image names left out, whatever `include` says.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// The visibilities of the images taken; `["public"]` where absent.
    pub visibility: Option<Vec<Visibility>>,
    /// Globs of the tags never announced, as they move from one image to
    /// the next or name no version; `["latest", "sha256-*"]` where absent,
    /// as a `sha256-<digest>` tag holds a signature or attestation.
    pub moving: Option<Vec<String>>,
    /// Who may see an image linked to a repository: `stricter`, the
    /// stricter of the image's visibility and its repository's, where
    /// absent, or `package`, the image's own.
    pub package_visibility: Option<PackageVisibility>,
    /// The most images a listing reads before it refuses the round; 1000
    /// where absent, and at most 100000.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub most_packages: Option<NonZeroUsize>,
    /// How long an image that left the owner is kept, with its cursor;
    /// "30d" where absent.
    pub keep_members: Option<Duration>,
    /// The project an image linked to a repository is announced as: a
    /// template over the repository's `repository.*`, as an owner source
    /// renders it, and the image's name as `image`; the repository's name
    /// where absent. An image linked to none is announced as its own name.
    pub project: Option<String>,
    /// How many of the newest versions the first poll announces; none
    /// where absent.
    #[serde(default)]
    pub backfill: usize,
    /// How many of an image's newest versions one page a poll reads asks
    /// for; 30 where absent.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub page: Option<NonZeroUsize>,
    /// The most pages of an image's versions one poll reads, a page after
    /// the first read only where the one before holds nothing the poll
    /// before had read; 4 where absent, and at most 16. A first poll reads
    /// one. A poll that stops there before it reaches what the poll before
    /// had read says so, and `herald status` and `herald doctor` name the
    /// source (ADR-0128).
    #[schemars(with = "Option<NonZeroUsize>")]
    pub pages: Option<NonZeroUsize>,
    /// How many identities each image's cursor remembers: where absent,
    /// 500, or every tag one poll may list, `pages` times `page`, where that
    /// is more; and at least `page` and that many (ADR-0128).
    #[schemars(with = "Option<NonZeroUsize>")]
    pub remembered: Option<NonZeroUsize>,
    /// The most of an answer parsed; "4MiB" where absent, and at most four
    /// times that.
    pub parse: Option<Size>,
}

impl GhcrOptions {
    /// Whether the options are sound.
    ///
    /// # Errors
    ///
    /// The first key that is not.
    pub fn check(&self) -> Result<(), String> {
        if !path_of_names(&self.owner, 1..=1) {
            return Err(format!(
                "\"{}\" is not an owner; give the organization's or user's name, of letters, digits, '.', '_' and '-'",
                self.owner
            ));
        }
        if let Some(api) = self.api.as_ref().filter(|api| !api_url(api)) {
            return Err(format!(
                "{} is not a web address; give GitHub's REST API, such as https://ghe.example/api/v3",
                herald_core::quoted_url(api)
            ));
        }
        if let Some(registry) = self
            .registry
            .as_ref()
            .filter(|registry| !registry_host(registry))
        {
            return Err(format!(
                "registry \"{registry}\" is not a registry's host; give it as registry.example or registry.example:5000"
            ));
        }
        self.selection()?;
        self.moving()?;
        if self.most_packages().get() > MOST_PACKAGES_ALLOWED {
            return Err(format!(
                "most_packages is at most {MOST_PACKAGES_ALLOWED}; lower it"
            ));
        }
        if let Some(project) = &self.project {
            SourceOptions::project_check(project, true)
                .map_err(|reason| format!("project {reason}"))?;
        }
        self.reading().check(PARSE_LIMIT)
    }

    /// The API base URL, without a trailing `/`.
    #[must_use]
    pub fn api(&self) -> String {
        self.api
            .as_deref()
            .unwrap_or(Forge::GitHub.api().url)
            .trim_end_matches('/')
            .to_owned()
    }

    /// The registry's host the images are named on.
    #[must_use]
    pub fn registry(&self) -> String {
        self.registry
            .clone()
            .or_else(|| Forge::GitHub.registry_at(&self.api()))
            .unwrap_or_default()
    }

    /// Which images the source takes.
    ///
    /// # Errors
    ///
    /// When a glob cannot be read.
    pub fn selection(&self) -> Result<Selection, String> {
        Ok(Selection {
            include: globs(&self.include)?,
            exclude: globs(&self.exclude)?,
            visibility: self
                .visibility
                .clone()
                .unwrap_or_else(|| vec![Visibility::Public]),
            ..Selection::default()
        })
    }

    /// The globs of the tags never announced.
    ///
    /// # Errors
    ///
    /// When a glob cannot be read.
    pub fn moving(&self) -> Result<Vec<Glob>, String> {
        self.moving.as_ref().map_or_else(
            || globs(&herald_wire::oci::MOVING.map(ToOwned::to_owned)),
            |moving| globs(moving),
        )
    }

    /// The most images one listing reads.
    #[must_use]
    pub fn most_packages(&self) -> NonZeroUsize {
        self.most_packages.unwrap_or(MOST_PACKAGES)
    }

    /// How a poll of an image reads, its cursor remembering every tag one
    /// poll may list, as a tag is told by its identity alone (ADR-0128).
    #[must_use]
    pub fn reading(&self) -> Reading {
        let reading =
            Reading::of(self.page, self.remembered, self.parse, PARSE_LIMIT).paging(self.pages);
        reading.listing(reading.reach(1, 0), self.remembered)
    }
}

fn globs(texts: &[String]) -> Result<Vec<Glob>, String> {
    texts
        .iter()
        .map(|text| Glob::new(text).map_err(|error| error.to_string()))
        .collect()
}

/// GitHub's container registry, as a kind of source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GhcrKind {}

impl SourceKind for GhcrKind {
    const NAME: &str = "ghcr";
    const DESCRIPTION: &str = "A GitHub owner's container images, each announced as the project of the repository it is linked to.";
    const PERMITS: &[Permit] = &[Permit {
        feature: "list the owner's container images and each image's versions",
        platform_permission: &["a personal access token (classic) with `read:packages`"],
        why: PACKAGES_WHY,
        documented: PACKAGES_DOCUMENTED,
        when: When::Always,
        job: Job::Token(crate::declared::PACKAGES_JOB),
        calls: &[
            Call {
                method: Method::Get,
                path: "/orgs/{}/packages",
            },
            Call {
                method: Method::Get,
                path: "/users/{}/packages",
            },
            Call {
                method: Method::Get,
                path: "/orgs/{}/packages/container/{}/versions",
            },
            Call {
                method: Method::Get,
                path: "/users/{}/packages/container/{}/versions",
            },
        ],
    }];
    const HOSTS: &[Host] = &[Host {
        origin: "{api=https://api.github.com}",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "the token as `Authorization: Bearer`, GitHub's `Accept` and API version headers, and herald's `User-Agent`",
        "the owner's and each image's name, in the path",
    ];

    type File = GhcrOptions;
    type Options = GhcrSource;

    fn checked(file: GhcrOptions) -> Result<GhcrSource, Fault> {
        file.check()
            .map(|()| GhcrSource {
                options: file,
                fitted: None,
            })
            .map_err(Fault::here)
    }
}

/// A `ghcr` source: the options its table reads into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhcrSource {
    /// The options its table reads into.
    pub options: GhcrOptions,
    /// The keys of its table the store lowered for its cursor to fit its
    /// records, once fitted (ADR-0042).
    pub fitted: Option<&'static [&'static str]>,
}

impl SourceConfig for GhcrSource {
    fn kind(&self) -> &'static str {
        GhcrKind::NAME
    }

    fn token(&self) -> Option<&SecretRef> {
        Some(&self.options.token)
    }

    fn kinds(&self) -> Vec<Kind> {
        vec![Kind::PACKAGE_VERSION]
    }

    fn remembers(&self, _peers: usize) -> Option<Remembers> {
        let options = &self.options;
        let bound = Bound::of(self.fitted.is_some(), options.remembered.is_some());
        Some(Remembers {
            identities: options.reading().remembered,
            each: options.registry().len() + 1 + Remembers::PATH + 1 + Remembers::NAME,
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
        let (reading, lowered) = options.reading().fitted(
            self.remembers(peers)?.fitting(most),
            (options.pages.is_none(), options.page.is_none()),
            (1, 0),
        )?;
        let options = GhcrOptions {
            pages: NonZeroUsize::new(reading.pages)
                .filter(|_| lowered[0])
                .or(options.pages),
            page: NonZeroUsize::new(reading.page)
                .filter(|_| lowered[1])
                .or(options.page),
            remembered: NonZeroUsize::new(reading.remembered),
            ..options.clone()
        };
        options.check().ok()?;
        Some(Source::new(Self {
            options,
            fitted: Some(herald_wire::lowered(lowered)),
        }))
    }

    fn backfill(&self) -> usize {
        self.options.backfill
    }

    fn unlisted(&self) -> bool {
        self.options
            .selection()
            .is_ok_and(|selection| selection.takes_unlisted())
    }

    fn poller(&self, token: Option<Credential>, _: bool) -> Polling {
        Polling::Many(Arc::new(Images::new(&self.options, token.map(Token::of))))
    }
}

/// A container image, as GitHub lists an owner's packages.
#[derive(Deserialize)]
struct Image {
    id: u64,
    name: String,
    visibility: Option<String>,
    repository: Option<GitHub>,
}

/// A version of an image, as GitHub lists it.
#[derive(Deserialize)]
struct Version {
    html_url: Option<String>,
    created_at: Timestamp,
    metadata: Option<Metadata>,
}

#[derive(Deserialize)]
struct Metadata {
    container: Option<Tags>,
}

#[derive(Deserialize)]
struct Tags {
    tags: Vec<String>,
}

/// A GitHub owner's container images, each taken by the selection polled
/// on its own.
#[derive(Debug)]
pub(crate) struct Images {
    api: String,
    owner: String,
    registry: String,
    selection: Selection,
    moving: Vec<Glob>,
    project: Option<ProjectName>,
    options: GhcrOptions,
    token: Option<Token>,
    kind: Arc<Mutex<Option<Owner>>>,
}

impl Images {
    pub(crate) fn new(options: &GhcrOptions, token: Option<Token>) -> Self {
        Self {
            api: options.api(),
            owner: options.owner.clone(),
            registry: options.registry(),
            selection: options.selection().unwrap_or_default(),
            moving: options.moving().unwrap_or_default(),
            project: options
                .project
                .as_deref()
                .and_then(|project| ProjectName::compile(project, Sandbox::DEFAULT).ok()),
            options: options.clone(),
            token,
            kind: Arc::new(Mutex::new(None)),
        }
    }

    /// The path under which GitHub serves the packages of the owner, as an
    /// `owner`; or why its name names nothing.
    fn base(&self, owner: Owner) -> Result<String, Unpolled> {
        packages(&self.api, (owner, &self.owner))
    }

    fn get(&self, url: String) -> Request {
        authorized(
            Forge::GitHub,
            Request::new(Method::Get, SecretText::plain(url)).at_most(self.options.reading().parse),
            self.token.as_ref(),
        )
    }

    /// The image `image`, as a member, seen as `seen` says.
    fn member_of(image: Image, seen: PackageVisibility) -> Listed {
        let own = image
            .visibility
            .as_deref()
            .map_or(Visibility::Private, named);
        let linked = image
            .repository
            .map(|repository| Box::new(Listed::from(repository)));
        let visibility = match (seen, &linked) {
            (PackageVisibility::Stricter, Some(repository)) => own.max(repository.visibility),
            _ => own,
        };
        Listed {
            id: image.id.to_string(),
            path: image.name.clone(),
            name: image.name,
            topics: Vec::new(),
            properties: BTreeMap::new(),
            visibility,
            archived: false,
            fork: false,
            template: false,
            language: None,
            linked,
        }
    }

    async fn list(
        &self,
        http: &dyn DynHttp,
        known: Option<&Listing>,
    ) -> Result<Expanded, Unlisted> {
        let mut owner = known.map_or(Owner::Organization, |known| known.owner);
        let most = self.options.most_packages();
        let page = Forge::GitHub.api().listed_page;
        let mut listed = Vec::new();
        let mut pages = Vec::new();
        loop {
            let number = pages.len() + 1;
            let url = format!(
                "{}?package_type=container&per_page={page}&page={number}",
                self.base(owner).map_err(Unlisted::Failed)?
            );
            let answer = http
                .answer(self.get(url))
                .await
                .map_err(|error| Unlisted::Failed(Unpolled::unreachable(error)))?;
            if answer.status == status::NOT_FOUND && number == 1 && owner == Owner::Organization {
                owner = Owner::User;
                continue;
            }
            crate::limited::answered(Forge::GitHub, Forge::GitHub.api().packages, &answer)
                .map_err(failed)?;
            let images: Vec<Image> = herald_wire::read(
                Forge::GitHub.api().packages,
                self.options.reading().parse,
                answer.whole(),
            )
            .map_err(failed)?;
            let more = next(&answer) && !images.is_empty();
            pages.push(herald_wire::validators(&answer).etag);
            let seen = self.options.package_visibility.unwrap_or_default();
            listed.extend(images.into_iter().map(|image| Self::member_of(image, seen)));
            if listed.len() > most.get() {
                return Err(Unlisted::Over(format!(
                    "{} lists more than {most} container images, most_packages; raise it, or narrow include and exclude",
                    self.owner
                )));
            }
            if !more {
                break;
            }
        }
        *self.kind.lock().unwrap_or_else(PoisonError::into_inner) = Some(owner);
        Ok(Expanded::Listed {
            members: listed
                .into_iter()
                .filter(|image| self.selection.takes(image))
                .collect(),
            owner,
            pages,
            file: None,
            missing: Vec::new(),
            notes: Vec::new(),
        })
    }
}

fn failed(error: SourceError) -> Unlisted {
    Unlisted::Failed(Unpolled::unread(error))
}

impl Expand for Images {
    fn api(&self) -> &str {
        &self.api
    }

    fn member_nouns(&self) -> (&'static str, &'static str) {
        ("container image", "container images")
    }

    fn pushed(&self) -> bool {
        false
    }

    fn standing(&self, image: &Listed) -> Option<herald_kinds::Standing> {
        image
            .linked
            .as_ref()
            .map(|repository| herald_kinds::Standing::new(&self.api, &repository.path, true))
    }

    fn keep_members(&self) -> SignedDuration {
        self.options
            .keep_members
            .map_or(KEEP_MEMBERS, |kept| kept.0)
    }

    fn remembered(&self) -> usize {
        self.options.reading().remembered
    }

    fn listed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        known: Option<&'a Listing>,
    ) -> Boxed<'a, Result<Expanded, Unlisted>> {
        Box::pin(self.list(http, known))
    }

    fn member(&self, image: &Listed) -> Arc<dyn Poll> {
        let known = *self.kind.lock().unwrap_or_else(PoisonError::into_inner);
        let (first, fallback) = match known {
            Some(owner) => (owner, None),
            None => (Owner::Organization, Some(Owner::User)),
        };
        Arc::new(ImageVersions {
            api: self.api.clone(),
            first,
            fallback,
            image: image.name.clone(),
            project: self.project(image).unwrap_or(image.name.clone()),
            owner: self.owner.clone(),
            registry: self.registry.clone(),
            moving: self.moving.clone(),
            visibility: image.visibility,
            reading: self.options.reading(),
            token: self.token.clone(),
        })
    }

    fn origin(&self, image: &Listed) -> herald_core::Origin {
        let package = format!("{}/{}", self.owner, image.name);
        let linked = image.linked.as_deref();
        herald_core::Origin {
            topics: linked
                .map(|repository| repository.topics.clone())
                .unwrap_or_default(),
            properties: linked
                .map(|repository| repository.properties.clone())
                .unwrap_or_default(),
            visibility: image.visibility,
            ..herald_core::Origin::of_package(GhcrKind::NAME, &self.registry, &self.owner, &package)
        }
    }

    fn project(&self, image: &Listed) -> Result<String, String> {
        match (&image.linked, &self.project) {
            (Some(repository), Some(project)) => project
                .render_image(repository, &image.name)
                .map_err(|error| error.to_string()),
            (Some(repository), None) => Ok(repository.name.clone()),
            (None, _) => Ok(image.name.clone()),
        }
    }

    fn takes(&self, image: &Listed) -> bool {
        self.selection.takes(image)
    }

    fn fingerprint(&self) -> String {
        herald_core::digest(&format!(
            "ghcr\n{}\n{}\n{:?}\n{:?}",
            self.api,
            self.owner,
            self.selection,
            self.options.package_visibility.unwrap_or_default()
        ))
    }
}

/// One container image's versions, each tag that does not move announced
/// under the registry's identity.
#[derive(Debug)]
struct ImageVersions {
    api: String,
    first: Owner,
    fallback: Option<Owner>,
    image: String,
    project: String,
    owner: String,
    registry: String,
    moving: Vec<Glob>,
    visibility: Visibility,
    reading: Reading,
    token: Option<Token>,
}

/// What a request names an image.
const IMAGE: &str = "image";
/// When GitHub lists a package version as made.
const CREATED_AT: &str = "created_at";

/// The path under which GitHub serves the packages of the owner `name`, as
/// an `owner`; or why the name names nothing.
fn packages(api: &str, (owner, name): (Owner, &str)) -> Result<String, Unpolled> {
    let account = match owner {
        Owner::Organization => "orgs",
        Owner::User => "users",
    };
    Ok(format!("{api}/{account}/{}/packages", whole(name, OWNER)?))
}

impl ImageVersions {
    /// Where the image's versions are listed under the packages of its
    /// owner as an `owner`.
    fn listing(&self, owner: Owner) -> Result<String, Unpolled> {
        let base = packages(&self.api, (owner, &self.owner))?;
        Ok(format!(
            "{base}/container/{}/versions?per_page={}",
            whole(&self.image, IMAGE)?,
            self.reading.page
        ))
    }

    /// The request for `url`, with the image's token.
    fn get(&self, url: String) -> Request {
        authorized(
            Forge::GitHub,
            Request::new(Method::Get, SecretText::plain(url)).at_most(self.reading.parse),
            self.token.as_ref(),
        )
    }

    fn request(&self, owner: Owner, cursor: Option<&Cursor>) -> Result<Request, Unpolled> {
        Ok(self.get(self.listing(owner)?).conditional(
            cursor.and_then(|cursor| cursor.etag.as_deref()),
            cursor.and_then(|cursor| cursor.last_modified.as_deref()),
        ))
    }

    /// The versions `read` lists, the newest page of them and each made at
    /// or after `since`, when the newest the poll before read was made.
    fn events(&self, read: &Back, since: Option<Timestamp>) -> Result<Polled, SourceError> {
        let what = Forge::GitHub.api().versions;
        let mut versions: Vec<Version> = Vec::new();
        for answer in read.pages() {
            crate::limited::answered(Forge::GitHub, what, answer)?;
            versions.extend(herald_wire::read::<Vec<Version>>(
                what,
                self.reading.parse,
                answer.whole(),
            )?);
        }
        let mut found: Vec<(String, Option<String>, Timestamp)> = versions
            .into_iter()
            .flat_map(|version| {
                let tags = version
                    .metadata
                    .and_then(|metadata| metadata.container)
                    .map(|container| container.tags)
                    .unwrap_or_default();
                tags.into_iter()
                    .map(move |tag| (tag, version.html_url.clone(), version.created_at))
            })
            .filter(|(tag, _, _)| !self.moving.iter().any(|glob| glob.matches(tag)))
            .collect();
        found.sort_by_key(|(_, _, created)| std::cmp::Reverse(*created));
        let newest = since.max(found.first().map(|(_, _, created)| *created));
        let events = found
            .into_iter()
            .enumerate()
            .filter(|(at, (_, _, created))| {
                *at < self.reading.page || since.is_some_and(|since| *created >= since)
            })
            .map(|(_, (tag, url, created))| self.event(&tag, url, created))
            .collect::<Result<Vec<Event>, SourceError>>()?;
        let kept = herald_wire::validators(read.first());
        Ok(Polled {
            events: once(events),
            etag: kept.etag,
            last_modified: kept.last_modified,
            reached: newest
                .map(|newest| BTreeMap::from([(Signal::Package.name().to_owned(), newest)]))
                .unwrap_or_default(),
            cut: read.cut,
            ..Polled::default()
        })
    }

    fn event(
        &self,
        tag: &str,
        url: Option<String>,
        created: Timestamp,
    ) -> Result<Event, SourceError> {
        let mut attributes = versioned(tag.to_owned(), prerelease_version(tag));
        attributes.insert(
            PACKAGE.to_owned(),
            herald_core::Attribute::Text(self.image.clone()),
        );
        attributes.insert(
            PACKAGE_TYPE.to_owned(),
            herald_core::Attribute::Text("container".to_owned()),
        );
        let draft = Draft {
            identity: container(&self.registry, (&self.owner, &self.image), tag)
                .as_str()
                .to_owned(),
            kind: Kind::PACKAGE_VERSION,
            project: self.project.clone(),
            title: format!("{} {tag}", self.image),
            attributes,
            body: String::new(),
            links: url
                .map(|url| BTreeMap::from([(RELEASE_LINK.to_owned(), url)]))
                .unwrap_or_default(),
            occurred: created,
        };
        Event::normalise(draft)
            .map(|event| event.seen_as(self.visibility))
            .map_err(|problem| SourceError::Invalid {
                what: Forge::GitHub.api().versions,
                problem,
            })
    }
}

impl Poll for ImageVersions {
    fn api(&self) -> &str {
        &self.api
    }

    fn remembered(&self) -> usize {
        self.reading.remembered
    }

    fn polled<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        cursor: Option<&'a Cursor>,
        _: jiff::Timestamp,
    ) -> Boxed<'a, Result<Option<Polled>, Unpolled>> {
        Box::pin(async move {
            let mut owner = self.first;
            let mut request = self.request(owner, cursor)?;
            let mut asked = request.url.expose().to_string();
            let mut answer = http.answer(request).await.map_err(Unpolled::unreachable)?;
            if let Some(fallback) = self.fallback.filter(|_| answer.status == status::NOT_FOUND) {
                owner = fallback;
                request = self.request(owner, cursor)?;
                asked = request.url.expose().to_string();
                answer = http.answer(request).await.map_err(Unpolled::unreachable)?;
            }
            if Forge::unchanged(&answer) {
                return Ok(None);
            }
            let since =
                cursor.and_then(|cursor| cursor.reached.get(Signal::Package.name()).copied());
            let url = self.listing(owner)?;
            let numbered =
                |number: usize| Ok::<_, Unpolled>(self.get(format!("{url}&page={number}")));
            let weighed = |page: &Response| {
                Held::dated(
                    (Stamp::listed(CREATED_AT), self.reading.parse),
                    page.whole(),
                )
            };
            let further = Further {
                forge: Forge::GitHub,
                api: &self.api,
                token: self.token.as_ref(),
                what: Forge::GitHub.api().versions,
                reading: self.reading,
            };
            let read = back(
                &http,
                further,
                ((answer, asked), Before::Dated(since)),
                &numbered,
                &weighed,
            )
            .await?;
            self.events(&read, since)
                .map(Some)
                .map_err(Unpolled::unread)
        })
    }
}

#[cfg(test)]
mod tests;
