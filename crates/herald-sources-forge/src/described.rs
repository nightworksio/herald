//! A repository and its releases, as its forge's REST API describes them
//! through Lunarlight's client (ADR-0149).

use herald_core::{Cursor, Delivered, Event, Polled, PrereleaseRule, Validators, Visibility};
use herald_kinds::Unpolled;
use herald_wire::SourceError;
use lunarlight_forge::{Details, Judged, OwnerKind, Release};
use lunarlight_http::DynHttp;

use crate::asked::found;
use crate::paging::once;
use crate::wire::{ForgeRelease, event};
use crate::{Forge, Origin, Repository, Token};

/// The name a poll keeps how far the releases listing reached under.
pub(crate) const RELEASES: &str = "release";

/// A repository, as its forge's API describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    /// Its id, its name and its page.
    pub repository: Repository,
    /// Where its events come from.
    pub origin: herald_core::Origin,
    owner_kind: Option<OwnerKind>,
}

impl Described {
    fn of(origin: &Origin, details: &Details) -> Self {
        let delivered = Delivered {
            path: details.path().to_owned(),
            topics: Some(details.topics().to_vec()),
            properties: Some(details.properties().iter().cloned().collect()),
            visibility: Some(seen_by(details.visibility())),
            ..Delivered::default()
        };
        let id = details.id();
        Self {
            repository: Repository {
                id,
                name: details.title().to_owned(),
                page: Some(details.url().to_owned()),
            },
            origin: crate::delivered::origin(
                origin.forge(),
                &origin.host(),
                (id.to_string(), delivered),
            ),
            owner_kind: details.owner_kind(),
        }
    }

    /// Whether its owner is an organization, as GitHub says.
    pub(crate) fn of_an_organization(&self) -> bool {
        self.owner_kind == Some(OwnerKind::Organization)
    }
}

/// Who may see a repository of `visibility`: those it is shared with where
/// herald knows it by no other name.
pub(crate) const fn seen_by(visibility: lunarlight_forge::Visibility) -> Visibility {
    match visibility {
        lunarlight_forge::Visibility::Public => Visibility::Public,
        lunarlight_forge::Visibility::Internal => Visibility::Internal,
        _ => Visibility::Private,
    }
}

impl Origin {
    /// The repository, as its forge describes it through `http` to `token`.
    ///
    /// # Errors
    ///
    /// Where the forge cannot be reached, or does not answer with the
    /// repository.
    pub async fn described(
        &self,
        http: &(dyn DynHttp + '_),
        token: Option<&Token>,
    ) -> Result<Described, Unpolled> {
        let asked = self.asked(token, self.reading().parse);
        let what = self.forge().api().repository;
        let details = found(http, what, asked.map(|asked| asked.details())).await?;
        Ok(Described::of(self, &details))
    }

    /// The release tagged `tag`, asked through `http` with `token`.
    ///
    /// # Errors
    ///
    /// Where the forge cannot be reached, or does not answer with the
    /// release, or the tag names nothing in a URL path.
    pub async fn release(
        &self,
        http: &(dyn DynHttp + '_),
        (tag, token): (&str, Option<&Token>),
    ) -> Result<Release, Unpolled> {
        let asked = self.asked(token, self.reading().parse);
        let what = self.forge().api().release;
        Ok(found(http, what, asked.and_then(|asked| asked.release(tag))).await?)
    }

    /// The releases listing, asked through `http` with `token` and read back
    /// as far as `cursor` says, each release dated by when it was published,
    /// or else made (ADR-0128): GitHub dates a release made of an older
    /// commit by that commit, so one published since the poll before but
    /// made before it would read as one it had read.
    pub(crate) async fn releases(
        &self,
        http: &(dyn DynHttp + '_),
        token: Option<&Token>,
        cursor: Option<&Cursor>,
    ) -> Result<Released, Unpolled> {
        let reading = self.reading();
        let validators = lunarlight_http::Validators::given(
            cursor.and_then(|cursor| cursor.etag.as_deref()),
            cursor.and_then(|cursor| cursor.last_modified.as_deref()),
        );
        let since = cursor.and_then(|cursor| cursor.reached.get(RELEASES).copied());
        let before = lunarlight_http::Cursor::new(validators, since, Vec::new());
        let asked = self.asked(token, reading.parse).map(|asked| {
            let listing = asked.releases();
            listing.read_back(before, reading.pages).every()
        });
        let read = found(http, self.forge().api().releases, asked).await?;
        Ok(Released { read, since })
    }
}

/// The releases a poll read back, and when the newest the poll before read
/// was published.
pub(crate) struct Released {
    read: lunarlight_http::Polled<Judged<Release>>,
    since: Option<jiff::Timestamp>,
}

impl Released {
    /// Whether the listing changed since the poll before.
    pub(crate) const fn changed(&self) -> bool {
        self.read.changed()
    }

    /// The published ones as events of `repository` on `forge`, newest
    /// first, each pre-release told by `rule`, with the validators of the
    /// listing, how far it was read, and whether it was cut (ADR-0128).
    ///
    /// # Errors
    ///
    /// Where one makes no event.
    pub(crate) fn polled(
        self,
        forge: Forge,
        repository: &Repository,
        rule: PrereleaseRule,
    ) -> Result<Polled, SourceError> {
        let cursor = self.read.cursor();
        let newest = cursor.mark().max(self.since);
        let Validators {
            etag,
            last_modified,
        } = herald_wire::kept(cursor.validators());
        let cut = self.read.cut();
        let events = self
            .read
            .items()
            .iter()
            .filter_map(|judged| {
                forge
                    .announced((forge.api().releases, repository), judged.item(), rule)
                    .transpose()
            })
            .collect::<Result<Vec<Event>, SourceError>>()?;
        Ok(Polled {
            events: once(events),
            etag,
            last_modified,
            reached: newest
                .map(|newest| (RELEASES.to_owned(), newest))
                .into_iter()
                .collect(),
            cut,
            ..Polled::default()
        })
    }
}

impl Forge {
    /// The event `release` of `repository` announces, its pre-release told
    /// by `rule`: a published release that is not a draft, or nothing.
    ///
    /// # Errors
    ///
    /// Where it makes no event.
    pub fn of_release(
        self,
        repository: &Repository,
        release: &Release,
        rule: PrereleaseRule,
    ) -> Result<Option<Event>, SourceError> {
        self.announced((self.api().release, repository), release, rule)
    }

    /// The event `release` of `repository`, read of `what`, announces.
    pub(crate) fn announced(
        self,
        (what, repository): (&'static str, &Repository),
        release: &Release,
        rule: PrereleaseRule,
    ) -> Result<Option<Event>, SourceError> {
        event(what, repository, ForgeRelease::listed(self, release), rule)
    }
}

#[cfg(test)]
mod tests;
