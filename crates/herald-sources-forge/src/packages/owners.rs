//! An owner's packages on GitHub and Forgejo, listed once and each kept by
//! the repository it is linked to (ADR-0035).

use std::collections::BTreeMap;

use herald_core::{Cursor, Owner, Visibility};
use herald_kinds::Unpolled;
use jiff::Timestamp;
use lunarlight_forge::{Judged, Package};
use lunarlight_http::DynHttp;
use serde::Deserialize;

use super::versions::{Holder, every, published};
use super::{
    Asking, CONTAINER, Found, Linked, Packaged, container, given, host_of, packaged, reached, read,
};
use crate::Forge;
use crate::asked::not_found;
use crate::described::seen_by;
use crate::forge::{OWNER, whole};
use crate::options::GITHUB_PACKAGE_TYPES;
use crate::owner::{named, next};

/// How Forgejo names an owner any signed-in user may see.
const LIMITED: &str = "limited";
/// The prefix of a container version Forgejo names by its digest alone.
const DIGEST: &str = "sha256:";

/// An owner's packages, as one listing found them, by the forge id of the
/// repository each is linked to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnerPackages {
    /// What kind of account the owner is.
    account: Owner,
    /// The owner, as the forge names it.
    login: String,
    linked: BTreeMap<String, Vec<Entry>>,
    /// Whether the listing stopped at the most pages one poll reads before
    /// it reached a version the poll before had read (ADR-0128).
    cut: bool,
}

impl OwnerPackages {
    /// The forge id of each repository a package is linked to.
    pub(crate) fn linked(&self) -> impl Iterator<Item = &String> {
        self.linked.keys()
    }

    /// Whether a package is linked to the repository `id`.
    pub(crate) fn holds(&self, id: &str) -> bool {
        self.linked.contains_key(id)
    }
}

/// A package an owner's listing names: a GitHub package, whose versions are
/// asked apart, or a Forgejo package version.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    /// A GitHub package of the type `kind`, on the forge at `host`, seen as
    /// `visibility` lets it be.
    Package {
        kind: &'static str,
        name: String,
        host: String,
        visibility: Visibility,
    },
    /// A Forgejo package version.
    Version(Found),
}

/// A package version, as Forgejo lists an owner's.
#[derive(Deserialize)]
struct ForgejoPackage {
    owner: Option<ForgejoOwner>,
    repository: Option<Linked>,
    #[serde(rename = "type")]
    kind: String,
    name: String,
    version: String,
    created_at: Timestamp,
    html_url: String,
}

/// A package's owner, as Forgejo names it, by who may see it.
#[derive(Deserialize)]
struct ForgejoOwner {
    visibility: Option<String>,
}

/// Who may see a package Forgejo lists of `owner`, which a package takes
/// from its owner: any signed-in user of a `limited` owner's, as internal,
/// and private where Forgejo names none, or one herald does not know.
fn forgejo_visibility(owner: Option<&ForgejoOwner>) -> Visibility {
    match owner.and_then(|owner| owner.visibility.as_deref()) {
        Some(LIMITED) => Visibility::Internal,
        visibility => visibility.map_or(Visibility::Private, named),
    }
}

/// The forge id `linked` of the repository a package is linked to, where
/// it is linked to one and it is `only`, where that is given.
fn kept(linked: Option<u64>, only: Option<&str>) -> Option<String> {
    linked
        .map(|id| id.to_string())
        .filter(|id| only.is_none_or(|only| only == id))
}

impl Asking<'_> {
    /// The packages the forge lists for `login`, an `account`, each kept by
    /// the repository it is linked to where the source takes it; of the
    /// repository `only` alone where it is given, read back until a version
    /// published before `since`, where that is given.
    pub(crate) async fn listed(
        &self,
        http: &(dyn DynHttp + '_),
        (login, account): (&str, Owner),
        (only, since): (Option<&str>, Option<Timestamp>),
    ) -> Result<OwnerPackages, Unpolled> {
        let mut owned = OwnerPackages {
            account,
            login: login.to_owned(),
            linked: BTreeMap::new(),
            cut: false,
        };
        if self.origin.forge() == Forge::Forgejo {
            self.forgejo(http, &mut owned, (only, since)).await?;
        } else {
            self.github(http, &mut owned, only).await?;
        }
        Ok(owned)
    }

    /// Each GitHub package of `owned`'s owner of a type the source takes,
    /// kept in `owned` by the repository it is linked to, `only` where it
    /// is given.
    async fn github(
        &self,
        http: &(dyn DynHttp + '_),
        owned: &mut OwnerPackages,
        only: Option<&str>,
    ) -> Result<(), Unpolled> {
        let what = Forge::GitHub.api().packages;
        let most = self.packaging.most.get();
        let limits = super::versions::whole(
            most,
            self.packaging.listed_page.get(),
            self.origin.reading().parse,
        );
        let mut listed = 0_usize;
        for kind in GITHUB_PACKAGE_TYPES
            .into_iter()
            .filter(|kind| self.packaging.takes_type(kind))
        {
            let asked = self
                .holder(&owned.login)
                .owner(owned.account, limits)
                .and_then(|owner| owner.packages(Some(kind)));
            let page = every(http, what, asked)
                .await?
                .ok_or_else(|| Unpolled::unread(not_found(what)))?;
            listed = listed.saturating_add(page.items().len());
            if !page.whole() || listed > most {
                return Err(self.over(what));
            }
            for package in page.into_items() {
                let Some(id) = kept(package.repository_id(), only)
                    .filter(|_| self.packaging.takes(package.name()))
                else {
                    continue;
                };
                owned.linked.entry(id).or_default().push(Entry::Package {
                    kind,
                    name: package.name().to_owned(),
                    host: host_of(package.url(), what)?,
                    visibility: package.visibility().map_or(Visibility::Private, seen_by),
                });
            }
        }
        Ok(())
    }

    /// The owner `login`, whose packages GitHub is asked for.
    fn holder<'a>(&'a self, login: &'a str) -> Holder<'a> {
        Holder {
            api: self.origin.api(),
            token: self.token,
            login,
        }
    }

    /// Each Forgejo package version of `owned`'s owner the source takes,
    /// kept in `owned` by the repository it is linked to: where `only` is
    /// given, newest first until the repository has a page of them and,
    /// where `since` is given, one published before it or the most
    /// pages one poll reads, which `owned` records as cut; and otherwise
    /// every one.
    async fn forgejo(
        &self,
        http: &(dyn DynHttp + '_),
        owned: &mut OwnerPackages,
        (only, since): (Option<&str>, Option<Timestamp>),
    ) -> Result<(), Unpolled> {
        let what = Forge::Forgejo.api().packages;
        let only_type = self
            .packaging
            .only_type()
            .map_or_else(String::new, |kind| format!("&type={kind}"));
        let base = format!("/packages/{}", whole(&owned.login, OWNER)?);
        let wanted = self.origin.reading().page;
        let mut listed = 0;
        let mut number = 1;
        loop {
            let path = format!(
                "{base}?limit={}&page={number}{only_type}",
                self.packaging.listed_page
            );
            let answer = self
                .ask(http, self.origin.rooted(&path, self.token))
                .await?;
            let page: Vec<ForgejoPackage> = read(self.origin, what, &answer)?;
            listed += page.len();
            if listed > self.packaging.most.get() {
                return Err(self.over(what));
            }
            let more = next(&answer) && !page.is_empty();
            for package in page {
                if let Some((id, found)) = self.forgejo_found(&owned.login, package, only)? {
                    owned
                        .linked
                        .entry(id)
                        .or_default()
                        .push(Entry::Version(found));
                }
            }
            let found = only.and_then(|only| owned.linked.get(only));
            let reached = since.is_none_or(|since| {
                found.into_iter().flatten().any(
                    |entry| matches!(entry, Entry::Version(version) if version.published < since),
                )
            });
            let filled = found.map_or(0, Vec::len) >= wanted;
            if !more || (filled && reached) {
                return Ok(());
            }
            if filled && number >= self.origin.reading().pages {
                owned.cut = true;
                return Ok(());
            }
            number += 1;
        }
    }

    /// The forge id of the repository `package`, a version Forgejo lists of
    /// `login`'s, is linked to and the version, where the source takes it
    /// and the repository is `only`, where that is given.
    fn forgejo_found(
        &self,
        login: &str,
        package: ForgejoPackage,
        only: Option<&str>,
    ) -> Result<Option<(String, Found)>, Unpolled> {
        let containing = package.kind == CONTAINER;
        let taken = self.packaging.takes_type(&package.kind)
            && self.packaging.takes(&package.name)
            && !(containing
                && (package.version.starts_with(DIGEST) || self.packaging.moves(&package.version)));
        let Some(id) = kept(package.repository.map(|linked| linked.id), only).filter(|_| taken)
        else {
            return Ok(None);
        };
        let host = host_of(Some(&package.html_url), Forge::Forgejo.api().packages)?;
        let visibility = forgejo_visibility(package.owner.as_ref());
        let identity = if containing {
            let registry = self.packaging.registry.as_deref().unwrap_or(&host);
            container(registry, (login, &package.name), &package.version)
        } else {
            packaged(
                &host,
                (&package.kind, login, &package.name),
                &package.version,
            )
        };
        Ok(Some((
            id,
            Found {
                identity,
                package: package.name,
                kind: package.kind,
                version: package.version,
                url: Some(package.html_url),
                published: package.created_at,
                visibility,
            },
        )))
    }

    /// The versions GitHub's `version` of the package `name` of the type
    /// `kind`, `login`'s on the forge at `host`, stands for, each seen as
    /// `visibility` lets it be: itself, or each of a container version's
    /// tags that does not move.
    fn github_found(
        &self,
        (kind, name, host, login): (&'static str, &str, &str, &str),
        (version, visibility): (&Package, Visibility),
    ) -> Result<Vec<Found>, Unpolled> {
        let published = published(Forge::GitHub.api().versions, version)?;
        let url = version.url().map(ToOwned::to_owned);
        let found = |identity, stands: &str| Found {
            identity,
            package: name.to_owned(),
            kind: kind.to_owned(),
            version: stands.to_owned(),
            url: url.clone(),
            published,
            visibility,
        };
        if kind != CONTAINER {
            let stands = version.version().unwrap_or_default();
            let identity = packaged(host, (kind, login, name), stands);
            return Ok(vec![found(identity, stands)]);
        }
        let registry = self.packaging.registry.as_deref().unwrap_or(host);
        Ok(version
            .tags()
            .iter()
            .filter(|tag| !self.packaging.moves(tag))
            .map(|tag| found(container(registry, (login, name), tag), tag))
            .collect())
    }

    /// The versions of the packages `owned` keeps for the repository `id`:
    /// each GitHub package's asked conditionally on the validators `cursor`
    /// keeps for it, which `found` records, and each Forgejo version as
    /// listed.
    pub(super) async fn versions(
        &self,
        http: &(dyn DynHttp + '_),
        (owned, id): (&OwnerPackages, &str),
        cursor: Option<&Cursor>,
        found: &mut Packaged,
    ) -> Result<Vec<Found>, Unpolled> {
        let what = Forge::GitHub.api().versions;
        let since = reached(cursor);
        found.cut |= owned.cut;
        let mut versions = Vec::new();
        for entry in owned.linked.get(id).into_iter().flatten() {
            let (kind, name, host, visibility) = match entry {
                Entry::Version(listed) => {
                    versions.push(listed.clone());
                    continue;
                }
                Entry::Package {
                    kind,
                    name,
                    host,
                    visibility,
                } => (*kind, name, host, *visibility),
            };
            let key = format!("{kind}/{name}");
            let held = cursor.and_then(|cursor| cursor.packages.get(&key));
            let read = self
                .holder(&owned.login)
                .versions(
                    http,
                    (owned.account, kind, name),
                    (given(held), since),
                    self.origin.reading(),
                )
                .await?
                .ok_or_else(|| Unpolled::unread(not_found(what)))?;
            found
                .validators
                .insert(key, herald_wire::kept(read.cursor().validators()));
            found.cut |= read.cut();
            for version in read.items().iter().map(Judged::item) {
                let of = (kind, name.as_str(), host.as_str(), owned.login.as_str());
                versions.extend(self.github_found(of, (version, visibility))?);
            }
        }
        Ok(versions)
    }
}
