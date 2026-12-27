//! An owner's events on GitHub, or its activity feed on Forgejo, read once
//! a round to name the members whose releases or tags changed (ADR-0030,
//! ADR-0031, ADR-0037).

use std::collections::BTreeSet;

use herald_core::{EventsRead, Owner, status};
use herald_kinds::{Changed, Unpolled};
use herald_wire::SourceError;
use lunarlight_forge::{Activity, Error, Every, Judged, Limits};
use lunarlight_http::{Cursor, DynHttp, Validators};

use crate::asked::{at, found};
use crate::{Forge, Token};

/// What `forge`'s events are called.
const fn what(forge: Forge) -> &'static str {
    match forge {
        Forge::Forgejo => "Forgejo's activity feed",
        Forge::GitHub | Forge::GitLab => "GitHub's events",
    }
}
/// How many events one page of GitHub's asks for: the most GitHub answers.
const GITHUB_PAGE: usize = 100;
/// How many pages of GitHub's events are read back: all GitHub keeps of an
/// owner's events, 300 events.
const GITHUB_PAGES: usize = 3;
/// The activity Forgejo names a release published by.
const PUBLISH_RELEASE: &str = "publish_release";
/// The activity Forgejo names a tag pushed by.
const PUSH_TAG: &str = "push_tag";
/// The event GitHub names a release by.
const RELEASE: &str = "ReleaseEvent";
/// The action of a release being published.
const PUBLISHED: &str = "published";
/// The event GitHub names a new branch or tag by.
const CREATE: &str = "CreateEvent";
/// What a `CreateEvent` names where it made a tag.
const TAG: &str = "tag";

/// Where and how an owner's events are asked.
pub(crate) struct Asking<'a> {
    pub(crate) forge: Forge,
    pub(crate) paged: (usize, usize),
    pub(crate) api: &'a str,
    pub(crate) name: &'a str,
    pub(crate) owner: Owner,
    pub(crate) token: Option<&'a Token>,
    pub(crate) parse: usize,
    pub(crate) tags: bool,
}

/// How many events a page of GitHub's asks for, and how many pages are read
/// back.
pub(crate) const GITHUB_PAGED: (usize, usize) = (GITHUB_PAGE, GITHUB_PAGES);

impl Asking<'_> {
    /// The read of the owner's events back to `last`, its first page
    /// conditional on the `ETag` `last` holds.
    ///
    /// # Errors
    ///
    /// Where the owner's name names nothing in a URL path.
    fn read(&self, last: Option<&EventsRead>) -> Result<Every<Activity>, Error> {
        let (size, pages) = self.paged;
        let limits = Limits::new().answer(self.parse).page(size);
        let api = at(self.forge, self.api, self.token, limits)?;
        let owner = match self.owner {
            Owner::Organization => api.organization(self.name),
            Owner::User => api.user(self.name),
        }?;
        let cursor = last.map_or_else(Cursor::default, |last| {
            let validators = Validators::given(last.etag.as_deref(), None);
            Cursor::new(validators, None, vec![last.newest.to_string()])
        });
        Ok(owner.activity()?.read_back(cursor, pages).every())
    }

    /// The member `activity` names a published release, or a tag made where
    /// tags are taken, of.
    fn released(&self, activity: &Activity) -> Option<String> {
        let released = match self.forge {
            Forge::Forgejo => {
                activity.said() == PUBLISH_RELEASE || (self.tags && activity.said() == PUSH_TAG)
            }
            Forge::GitHub | Forge::GitLab => {
                (activity.said() == RELEASE && activity.action() == Some(PUBLISHED))
                    || (self.tags
                        && activity.said() == CREATE
                        && activity.reference_kind() == Some(TAG))
            }
        };
        activity
            .repository_id()
            .filter(|_| released)
            .map(|id| id.to_string())
    }
}

/// The members whose releases, or tags where a member may announce them,
/// the owner's events name since `last`, read
/// conditionally on its `ETag`: every page GitHub keeps is read until one
/// reaches back to `last`, and where none does, or there is no `last`,
/// every member is polled. An event is newer by its id, as `last` holds
/// the newest id alone, so a read reaches back at any older one.
pub(crate) async fn changed(
    http: &(dyn DynHttp + '_),
    asking: &Asking<'_>,
    last: Option<&EventsRead>,
) -> Result<Changed, Unpolled> {
    let what = what(asking.forge);
    let polled = found(http, what, asking.read(last)).await?;
    if !polled.changed() {
        return match last.filter(|last| last.etag.is_some()) {
            Some(last) => Ok(Changed::Named {
                ids: BTreeSet::new(),
                read: last.clone(),
            }),
            None => Err(Unpolled::unread(SourceError::Answered {
                what,
                status: status::NOT_MODIFIED,
            })),
        };
    }
    let etag = polled.cursor().validators().etag().map(ToOwned::to_owned);
    let events = polled.items();
    let newest = events
        .first()
        .map_or(last.map_or(0, |last| last.newest), |event| {
            event.item().id()
        });
    let read = EventsRead { etag, newest };
    let reached = |last: &&EventsRead| events.iter().any(|event| event.item().id() <= last.newest);
    let Some(last) = last.filter(reached) else {
        return Ok(Changed::Gap(read));
    };
    let ids = events
        .iter()
        .map(Judged::item)
        .filter(|event| event.id() > last.newest)
        .filter_map(|event| asking.released(event))
        .collect();
    Ok(Changed::Named { ids, read })
}

#[cfg(test)]
mod tests;
