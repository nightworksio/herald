//! A GitLab project's packages and its container images' tags
//! (ADR-0035).

use herald_core::{Address, Cursor, Identity, Visibility};
use herald_kinds::Unpolled;
use lunarlight_forge::{Error, ImageTag, Judged, List, Repository as Project, run};
use lunarlight_http::DynHttp;

use super::versions::{every, published, whole};
use super::{
    Asking, CONTAINER, Found, Packaged, container, given, host_of, packaged, reached, seen_packages,
};
use crate::Forge;
use crate::asked::{found as asked, not_found, unasked};
use crate::forge::Repository;

/// The key of a project's listing of packages among the validators a
/// cursor keeps by package.
const LISTING: &str = "packages";
/// What GitLab's listing of a project's container images is called.
const IMAGES: &str = "GitLab's container images";
/// What GitLab's listing of an image's tags is called.
const TAGS: &str = "GitLab's image tags";
/// What GitLab's answer of one image tag is called.
const TAG: &str = "GitLab's image tag";
impl Asking<'_> {
    /// The newest versions of the packages and container images GitLab
    /// lists for the project `repository`, at `path` on the forge, each
    /// seen as the project's `visibility` lets it be.
    pub(super) async fn gitlab(
        &self,
        http: &(dyn DynHttp + '_),
        (repository, path, visibility): (&Repository, &str, Visibility),
        cursor: Option<&Cursor>,
        found: &mut Packaged,
    ) -> Result<Vec<Found>, Unpolled> {
        let api = Forge::GitLab.api();
        let page = repository.page.as_deref();
        let host = host_of(page, api.repository)?;
        let owner = path.rsplit_once('/').map_or(path, |(owner, _)| owner);
        let mut versions = Vec::new();
        if self.packaging.only_type() != Some(CONTAINER) {
            let refused = |error: Error| Unpolled::from(unasked(api.packages, &error));
            let reading = self.origin.reading();
            let before = lunarlight_http::Cursor::new(
                given(cursor.and_then(|cursor| cursor.packages.get(LISTING))),
                reached(cursor),
                Vec::new(),
            );
            let listing = self
                .origin
                .asked(self.token, reading.parse)
                .and_then(|project| project.packages(self.packaging.only_type()))
                .map_err(refused)?;
            let read = run(listing.read_back(before, reading.pages).every(), http)
                .await
                .map_err(refused)?
                .ok_or_else(|| Unpolled::unread(not_found(api.packages)))?;
            found.validators.insert(
                LISTING.to_owned(),
                herald_wire::kept(read.cursor().validators()),
            );
            found.cut |= read.cut();
            let origin = page
                .and_then(Address::parse)
                .map(|address| address.origin())
                .unwrap_or_default();
            for package in read.items().iter().map(Judged::item) {
                let (kind, name) = (package.kind(), package.name());
                let Some(version) = package
                    .version()
                    .filter(|_| self.packaging.takes_type(kind) && self.packaging.takes(name))
                else {
                    continue;
                };
                versions.push(Found {
                    identity: packaged(&host, (kind, owner, name), version),
                    package: name.to_owned(),
                    kind: kind.to_owned(),
                    version: version.to_owned(),
                    url: package.url().map(|path| format!("{origin}{path}")),
                    published: published(api.packages, package)?,
                    visibility,
                });
            }
        }
        if self.packaging.takes_type(CONTAINER) {
            versions.extend(
                self.images(http, (repository, path, visibility), cursor, found)
                    .await?,
            );
        }
        Ok(versions)
    }

    /// Every item of the listing of `what` that `project`'s registry keeps,
    /// as many as the source reads, `listed` counting them all.
    async fn registered<T: Send>(
        &self,
        http: &(dyn DynHttp + '_),
        (what, asked): (&'static str, Result<List<T>, Error>),
        listed: &mut usize,
    ) -> Result<Vec<T>, Unpolled> {
        let read = every(http, what, asked)
            .await?
            .ok_or_else(|| Unpolled::unread(not_found(what)))?;
        *listed = listed.saturating_add(read.items().len());
        if !read.whole() || *listed > self.packaging.most.get() {
            return Err(self.over(what));
        }
        Ok(read.into_items())
    }

    /// The project, each listing of its registry read whole.
    fn project(&self) -> Result<Project, Error> {
        let limits = whole(
            self.packaging.most.get(),
            self.packaging.listed_page.get(),
            self.origin.reading().parse,
        );
        self.origin.within(self.token, limits)
    }

    /// The tags of the container images GitLab lists for the project
    /// `repository`, seen as `visibility` lets them be: each unseen one read
    /// in full where the source has seen packages before, and remembered
    /// unread where it has not.
    async fn images(
        &self,
        http: &(dyn DynHttp + '_),
        (repository, path, visibility): (&Repository, &str, Visibility),
        cursor: Option<&Cursor>,
        found: &mut Packaged,
    ) -> Result<Vec<Found>, Unpolled> {
        let mut listed = 0;
        let images = self
            .registered(
                http,
                (IMAGES, self.project().and_then(|project| project.images())),
                &mut listed,
            )
            .await?;
        let page = repository.page.as_deref().unwrap_or_default();
        let mut versions = Vec::new();
        for image in images {
            let name = if image.name().is_empty() {
                path.to_owned()
            } else {
                format!("{path}/{}", image.name())
            };
            if !self.packaging.takes(&name) {
                continue;
            }
            let id = image.id();
            let tags: Vec<ImageTag> = self
                .registered(
                    http,
                    (
                        TAGS,
                        self.project().and_then(|project| project.image_tags(id)),
                    ),
                    &mut listed,
                )
                .await?;
            for tag in tags
                .into_iter()
                .filter(|tag| !self.packaging.moves(tag.name()))
            {
                let identity = self.located(tag.location(), tag.name());
                if cursor.is_some_and(|cursor| cursor.seen.contains(&identity)) {
                    found.listed.push(identity);
                    continue;
                }
                if !seen_packages(cursor) {
                    found.unread.push(identity);
                    continue;
                }
                let read = asked(
                    http,
                    TAG,
                    self.project()
                        .and_then(|project| project.image_tag(id, tag.name())),
                )
                .await?;
                let published = read.created().ok_or_else(|| {
                    Unpolled::Unreadable(format!("{TAG} {} has no creation time", tag.name()))
                })?;
                versions.push(Found {
                    identity,
                    package: name.clone(),
                    kind: CONTAINER.to_owned(),
                    version: tag.name().to_owned(),
                    url: Some(format!(
                        "{}/container_registry/{}",
                        page.trim_end_matches('/'),
                        image.id()
                    )),
                    published,
                    visibility,
                });
            }
        }
        Ok(versions)
    }

    /// The identity of the image tag at `location`, tagged `tag`, on the
    /// source's registry where it names one and the location's otherwise.
    fn located(&self, location: &str, tag: &str) -> Identity {
        let image = location
            .strip_suffix(tag)
            .and_then(|image| image.strip_suffix(':'))
            .unwrap_or(location);
        let (host, image) = image.split_once('/').unwrap_or(("", image));
        let registry = self.packaging.registry.as_deref().unwrap_or(host);
        let (owner, image) = image.rsplit_once('/').unwrap_or(("", image));
        container(registry, (owner, image), tag)
    }
}
