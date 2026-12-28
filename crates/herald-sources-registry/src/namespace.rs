//! A registry namespace's packages, each polled on its own as an owner's
//! members are: an npm scope, a Packagist vendor, a crates.io owner or a
//! Docker Hub namespace (ADR-0039).

use std::collections::BTreeMap;
use std::sync::Arc;

use herald_core::{Listed, Listing, Origin, Owner, Selection, Visibility, status};
use herald_kinds::{Expand, Expanded, Poll, Probed, Unlisted, Unpolled};
use herald_ports::Boxed;
use herald_wire::SourceError;
use jiff::SignedDuration;
use lunarlight_http::DynHttp;
use lunarlight_registry::{Answered, Kind, Limits, PACKAGIST_LISTING_API, Revisited};
use lunarlight_secret::Secret;

use crate::asked::{Asker, Stopped, found, written};
use crate::kind::Versions;
use crate::options::{RegistryOptions, VendorListing};
use crate::package::Package;
use crate::{Lister, Registry, docker_hub};

/// What crates.io's answer naming an owner is called.
const OWNER: &str = "crates.io's owner";

/// A registry namespace's packages, each taken by the selection polled on
/// its own.
#[derive(Debug)]
pub(crate) struct Namespaced {
    lister: Lister,
    registry: Registry,
    namespace: String,
    asker: Asker,
    bases: Vec<String>,
    listing_api: Option<String>,
    selection: Selection,
    options: RegistryOptions,
}

impl Namespaced {
    /// The packages of `namespace` on `lister`, taken as `options` say,
    /// asked with `token`.
    pub(crate) fn new(
        lister: Lister,
        namespace: &str,
        options: &RegistryOptions,
        token: Option<Secret<String>>,
    ) -> Self {
        let registry = lister.registry();
        let asker = Asker::new(registry, options, token);
        let listing_api = (lister == Lister::Packagist
            && options.listing() == VendorListing::Packagist)
            .then(|| {
                options
                    .listing_api
                    .as_deref()
                    .unwrap_or(PACKAGIST_LISTING_API)
                    .trim_end_matches('/')
                    .to_owned()
            });
        Self {
            lister,
            registry,
            namespace: namespace.to_owned(),
            bases: listing_api.as_ref().map_or_else(Vec::new, |listing| {
                vec![asker.api().to_owned(), listing.clone()]
            }),
            listing_api,
            asker,
            selection: options.selection().unwrap_or_default(),
            options: options.clone(),
        }
    }

    /// The listing of the namespace as Lunarlight asks for it: a Packagist
    /// vendor's at `listing_api`, which is sent no token, and each page of
    /// Docker Hub's by its number, so a mirror whose pages name Docker Hub's
    /// own next is read to its end.
    fn asked(&self) -> Result<lunarlight_registry::Namespace, Stopped> {
        let limits = Limits::new()
            .answer(self.options.reading(self.registry).parse)
            .page(self.options.listed_page(self.lister))
            .listed(self.options.most_listed().get());
        let api = match &self.listing_api {
            Some(listing) => self.asker.anonymous().at(limits)?.vendors_listed_at(
                &written(listing),
                lunarlight_registry::VendorListing::Packagist,
            )?,
            None => self.asker.at(limits)?.pages_by_number(),
        };
        let namespace = api.namespace(&self.namespace)?;
        Ok(if self.options.unscoped {
            namespace.unscoped()
        } else {
            namespace
        })
    }

    /// The package `name`, as a member.
    fn member_of(&self, name: &str, visibility: Option<Visibility>) -> Listed {
        let short = name.rsplit_once('/').map_or(name, |(_, short)| short);
        Listed {
            id: name.to_owned(),
            name: short.to_owned(),
            path: name.to_owned(),
            topics: Vec::new(),
            properties: BTreeMap::new(),
            visibility: visibility.unwrap_or_else(|| self.options.visibility()),
            archived: false,
            fork: false,
            template: false,
            language: None,
            linked: None,
        }
    }

    async fn list(
        &self,
        http: &dyn DynHttp,
        known: Option<&Listing>,
    ) -> Result<Expanded, Unlisted> {
        let fingerprint = self.fingerprint();
        let etag = known
            .filter(|known| known.fingerprint == fingerprint && known.pages.len() == 1)
            .and_then(|known| known.pages.first().cloned().flatten());
        let unlisted = |stopped: Stopped| self.unlisted(&stopped);
        let asked = self
            .asked()
            .map_err(unlisted)?
            .conditional(etag.as_deref(), None);
        let packages = match found(http, asked).await.map_err(unlisted)? {
            Revisited::Unchanged => return Ok(Expanded::Unchanged),
            Revisited::Answered(Answered::Missing) => return Err(self.missing()),
            Revisited::Answered(Answered::Found(packages)) => packages,
        };
        let listed = packages
            .packages()
            .iter()
            .map(|package| Ok(self.member_of(package.name(), self.seen(package)?)))
            .collect::<Result<Vec<Listed>, Unlisted>>()?;
        let members: Vec<Listed> = listed
            .into_iter()
            .filter(|package| self.selection.takes(package))
            .collect();
        let most_members = self.options.most_members();
        if members.len() > most_members.get() {
            return Err(Unlisted::Over(format!(
                "{} packages of {} are taken, more than most_members, {most_members}; raise it, or narrow include and exclude",
                members.len(),
                self.namespace
            )));
        }
        Ok(Expanded::Listed {
            members,
            owner: Owner::Organization,
            pages: vec![packages.etag().map(ToOwned::to_owned)],
            file: None,
            missing: Vec::new(),
            notes: Vec::new(),
        })
    }

    /// Who may see `package`, where the listing says: Docker Hub's says of
    /// every repository, and one it leaves out is refused, as it may be
    /// private.
    fn seen(&self, package: &lunarlight_registry::Listed) -> Result<Option<Visibility>, Unlisted> {
        match package.private() {
            Some(true) => Ok(Some(Visibility::Private)),
            Some(false) => Ok(Some(Visibility::Public)),
            None if self.lister.lists_visibility() => Err(self.unreadable(format!(
                "it does not say whether {} is private",
                package.name()
            ))),
            None => Ok(None),
        }
    }

    /// Why a listing `reason` says is no listing of the namespace fails.
    fn unreadable(&self, reason: String) -> Unlisted {
        Unlisted::Failed(Unpolled::unread(SourceError::Unreadable {
            what: self.lister.listing(),
            reason,
        }))
    }

    /// Why a listing the registry answered that it has none of fails: a
    /// crates.io owner is looked up before its crates are listed.
    fn missing(&self) -> Unlisted {
        let status = status::NOT_FOUND;
        Unlisted::Failed(self.denied(status).unwrap_or_else(|| {
            Unpolled::unread(SourceError::Answered {
                what: self.asked_first(),
                status,
            })
        }))
    }

    /// What the listing asks for first is called.
    const fn asked_first(&self) -> &'static str {
        match self.lister {
            Lister::CratesIo => OWNER,
            Lister::Npm | Lister::Packagist | Lister::DockerHub => self.lister.listing(),
        }
    }

    /// Why a listing that stopped as `stopped` says fails, naming what it
    /// listed where it is no package of the namespace.
    fn unlisted(&self, stopped: &Stopped) -> Unlisted {
        let error = &stopped.error;
        match error.reason() {
            Kind::TooMany => Unlisted::Over(format!(
                "{} lists more than {} packages, most_listed; raise it, or name a narrower {}",
                self.namespace,
                self.options.most_listed(),
                self.lister.key()
            )),
            Kind::Outside => {
                let name = error.named().map(ToString::to_string).unwrap_or_default();
                self.unreadable(self.outside(&name))
            }
            Kind::Unsupported => self.unreadable(
                "the Composer repository names no available-packages; name its packages one by one with package".to_owned(),
            ),
            _ => {
                let what = if stopped.asked == 1 {
                    self.asked_first()
                } else {
                    self.lister.listing()
                };
                Unlisted::Failed(
                    error
                        .status()
                        .filter(|_| !self.asker.unexchanged(stopped))
                        .and_then(|status| self.denied(status))
                        .unwrap_or_else(|| self.asker.unpolled(what, stopped)),
                )
            }
        }
    }

    /// Why a listing that names `name` is no listing of the namespace.
    fn outside(&self, name: &str) -> String {
        if !self.registry.writes_package(name) {
            return format!(
                "it names \"{name}\", which is not a package's name: {}, of letters, digits, '.', '_' and '-'",
                self.registry.shape()
            );
        }
        let lists = match self.lister {
            Lister::Packagist => "listing_api lists Packagist's vendors",
            Lister::CratesIo | Lister::Npm | Lister::DockerHub => {
                "api lists Docker Hub's namespaces"
            }
        };
        format!(
            "it names {name}, outside the {} {}; check that {lists}",
            self.lister.key(),
            self.namespace
        )
    }

    /// How to list a namespace whose listing was answered with `status`,
    /// where herald knows: npm's refusal to list an organization, and Docker
    /// Hub's to list a namespace without a sign-in.
    fn denied(&self, status: u16) -> Option<Unpolled> {
        let denied = matches!(status, status::UNAUTHORIZED | status::FORBIDDEN);
        let said = match self.lister {
            Lister::Npm if denied || status == status::NOT_FOUND => format!(
                "npm answered {status} to the listing of the organization {}; give a token that may read it, or name its packages one by one with package",
                self.namespace
            ),
            Lister::DockerHub if denied && !self.asker.signed() => format!(
                "Docker Hub answered {status} to the listing of the namespace {}, as it lists at most {} of a namespace's repositories without a sign-in; give username and token, or name its repositories one by one with package",
                self.namespace,
                docker_hub::ANONYMOUS_LISTED
            ),
            _ => return None,
        };
        Some(Unpolled::answered(status, said))
    }

    /// What reading the first page of a Docker Hub namespace's listing
    /// through `http` finds that doctor's listing of the namespace does not
    /// name: a token Docker Hub does not exchange, a page that counts no
    /// repositories, or a namespace holding more repositories than Docker
    /// Hub lists without a sign-in where the source gives none. A refused,
    /// unreadable or unreachable page is named by that listing, at the same
    /// key.
    async fn check(&self, http: &dyn DynHttp) -> Vec<Probed> {
        if self.lister != Lister::DockerHub {
            return Vec::new();
        }
        let read = match self.asked() {
            Ok(asked) => found(http, asked.first_page()).await,
            Err(stopped) => Err(stopped),
        };
        match read {
            Err(stopped) if self.asker.unexchanged(&stopped) => {
                let unpolled = self.asker.unpolled(self.lister.listing(), &stopped);
                vec![Probed::gap("token", unpolled.into_reason())]
            }
            Err(_) | Ok(Answered::Missing) => Vec::new(),
            Ok(Answered::Found(packages)) => match packages.counted() {
                Some(count) if !self.asker.signed() && count > docker_hub::ANONYMOUS_LISTED => {
                    vec![Probed::gap(
                        "token",
                        format!(
                            "the namespace {} holds {count} repositories, and Docker Hub lists at most {} of them without a sign-in; give username and token",
                            self.namespace,
                            docker_hub::ANONYMOUS_LISTED
                        ),
                    )]
                }
                Some(_) => Vec::new(),
                None => vec![Probed::gap(
                    self.lister.key(),
                    format!("{} are not counted", self.lister.listing()),
                )],
            },
        }
    }
}

impl Expand for Namespaced {
    fn api(&self) -> &str {
        self.asker.api()
    }

    fn bases(&self) -> &[String] {
        &self.bases
    }

    fn owner_key(&self) -> &'static str {
        self.lister.key()
    }

    fn member_nouns(&self) -> (&'static str, &'static str) {
        ("package", "packages")
    }

    fn pushed(&self) -> bool {
        false
    }

    fn keep_members(&self) -> SignedDuration {
        self.options.keep_members()
    }

    fn remembered(&self) -> usize {
        self.options.reading(self.registry).remembered
    }

    fn listed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        known: Option<&'a Listing>,
    ) -> Boxed<'a, Result<Expanded, Unlisted>> {
        Box::pin(self.list(http, known))
    }

    fn member(&self, package: &Listed) -> Arc<dyn Poll> {
        Arc::new(Versions {
            package: Package::new(self.registry, &package.path, &self.options),
            asker: self.asker.clone(),
            waits: None,
        })
    }

    fn origin(&self, package: &Listed) -> Origin {
        Origin {
            owner: self.namespace.trim_start_matches('@').to_owned(),
            visibility: package.visibility,
            ..Package::new(self.registry, &package.path, &self.options).origin()
        }
    }

    fn project(&self, package: &Listed) -> Result<String, String> {
        Ok(Package::new(self.registry, &package.path, &self.options)
            .project()
            .to_owned())
    }

    fn takes(&self, package: &Listed) -> bool {
        self.selection.takes(package)
    }

    fn probed<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Vec<Probed>> {
        Box::pin(self.check(http))
    }

    fn fingerprint(&self) -> String {
        herald_core::digest(&format!(
            "{:?}\n{}\n{}\n{:?}\n{:?}\n{:?}\n{}\n{:?}\n{}",
            self.registry,
            self.asker.api(),
            self.namespace,
            self.listing_api,
            self.selection,
            self.options.listing(),
            self.options.unscoped,
            self.options.visibility(),
            self.options.listed_page(self.lister)
        ))
    }
}

#[cfg(test)]
mod tests;
