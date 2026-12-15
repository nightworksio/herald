//! A repository's listing a poll asks under the validators it keeps, and the
//! names a kind's deliveries and listings are read as on each forge.

use herald_core::{Cursor, Validators};
use herald_kinds::Unpolled;
use herald_ports::{Answered as _, Answering as _};
use jiff::Timestamp;
use lunarlight_http::{DynHttp, Request, Response};

use crate::forge::validators;
use crate::limited::checked;
use crate::paging::{Back, Before, Further, Held, Stamp, UPDATED_AT, back};
use crate::runs::Found;
use crate::{Forge, Origin, Token};

/// What something is read as on each forge.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Named {
    pub(crate) github: &'static str,
    pub(crate) gitlab: &'static str,
    pub(crate) forgejo: &'static str,
}

impl Named {
    /// What it is read as on `forge`.
    pub(crate) const fn on(&self, forge: Forge) -> &'static str {
        match forge {
            Forge::GitHub => self.github,
            Forge::GitLab => self.gitlab,
            Forge::Forgejo => self.forgejo,
        }
    }
}

/// A poll's listing: the validators it was asked under, when the newest
/// item it listed when last read was last changed, and its pages.
#[derive(Debug)]
pub(crate) struct Asked {
    forge: Forge,
    kept: Option<Validators>,
    reached: Option<Timestamp>,
    ordered: Ordered,
    read: Back,
}

impl Asked {
    /// The listing at `path` of `origin`, read as `what`, asked through
    /// `http` with `token`, conditional on what `cursor` keeps under `key`
    /// where `ordered` says, and read back as far as `cursor` says, each
    /// item dated by when it was last changed (ADR-0128).
    pub(crate) async fn asked(
        http: &(dyn DynHttp + '_),
        (origin, token): (&Origin, Option<&Token>),
        (path, what): (&str, &'static str),
        (cursor, key): (Option<&Cursor>, &str),
        ordered: Ordered,
    ) -> Result<Self, Unpolled> {
        let since = cursor.and_then(|cursor| cursor.reached.get(key).copied());
        let (before, conditional) = ordered.read(since);
        let request = origin.get(path, token)?;
        let url = request.url.expose().to_string();
        let (kept, first) = first(http, request, (cursor, key), conditional).await?;
        let parse = origin.reading().parse;
        let numbered = |number: usize| origin.get(&format!("{path}&page={number}"), token);
        let held = |page: &Response| Held::dated((Stamp::listed(UPDATED_AT), parse), page.whole());
        let further = Further::of(origin, token, what);
        let read = back(http, further, ((first, url), before), &numbered, &held).await?;
        Ok(Self {
            forge: origin.forge(),
            kept,
            reached: since,
            ordered,
            read,
        })
    }

    /// The listing `request` asks of `forge` through `http`, conditional on
    /// what `cursor` keeps under `key`: its first page alone.
    pub(crate) async fn requested(
        http: &(dyn DynHttp + '_),
        (forge, request): (Forge, Request),
        (cursor, key): (Option<&Cursor>, &str),
    ) -> Result<Self, Unpolled> {
        let (kept, answer) = first(http, request, (cursor, key), true).await?;
        Ok(Self {
            forge,
            kept,
            reached: None,
            ordered: Ordered::ByChange,
            read: Back::alone(answer),
        })
    }

    /// Whether the listing changed since it was last read.
    pub(crate) fn changed(&self) -> bool {
        self.read.changed()
    }

    /// The validators to keep for it, and the body of each page read, read
    /// as `what`, where it changed; no body where it did not.
    ///
    /// # Errors
    ///
    /// Where a page read is no success.
    pub(crate) fn bodies(&self, what: &'static str) -> Result<(Validators, Vec<&[u8]>), Unpolled> {
        if !self.changed() {
            return Ok((self.kept.clone().unwrap_or_default(), Vec::new()));
        }
        let mut bodies = Vec::new();
        for page in self.read.pages() {
            checked(self.forge, what, page)?;
            bodies.push(page.whole());
        }
        Ok((validators(self.read.first()), bodies))
    }

    /// The validators to keep for it, and the body of its first page, read
    /// as `what`, where it changed.
    pub(crate) fn read(&self, what: &'static str) -> Result<(Validators, Option<&[u8]>), Unpolled> {
        self.bodies(what)
            .map(|(validators, bodies)| (validators, bodies.first().copied()))
    }

    /// `found` with how far the listing reached, kept under `key`, and
    /// whether it stopped at the most pages a poll reads (ADR-0128).
    pub(crate) fn reaching(&self, found: Found, key: &str) -> Found {
        let mut newest = self.changed().then_some(self.read.newest).flatten();
        if self.reached.is_none() && self.changed() && self.ordered.marked_when_answered() {
            newest = newest.max(self.read.first().date());
        }
        found.reaching(key, (newest, self.reached), self.read.cut)
    }
}

/// How a listing a poll reads is ordered, which says how it is read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ordered {
    /// By when each item last changed, the newest first: read back to a
    /// page that holds an item changed before the mark, its first page
    /// asked with the validators kept.
    ByChange,
    /// Held to what changed at or after the mark, as its path asks, and
    /// read whole once there is a mark. Where it is listed `by_change`, its
    /// first page is asked with the validators kept. Otherwise its first
    /// page is asked with none once there is a mark, as a first page that
    /// did not change says nothing past it, and a first poll, which reads
    /// the first page alone, marks the listing as read when the forge
    /// answered, as an item changed before then that the first page does
    /// not list is one changed before the poll.
    Since {
        /// Whether it is listed by when each item last changed, the newest
        /// first.
        by_change: bool,
    },
}

impl Ordered {
    /// How a listing read after a poll that reached `since` is read back,
    /// and whether its first page is asked with the validators kept.
    const fn read(self, since: Option<Timestamp>) -> (Before<'static>, bool) {
        match self {
            Self::ByChange => (Before::Dated(since), true),
            Self::Since { by_change } => (Before::Whole(since), by_change || since.is_none()),
        }
    }

    /// Whether a first poll marks the listing as read when the forge
    /// answered it.
    const fn marked_when_answered(self) -> bool {
        matches!(self, Self::Since { by_change: false })
    }
}

/// The validators `cursor` keeps under `key`, and the answer to `request`
/// asked through `http`, conditional on them where `conditional`.
async fn first(
    http: &(dyn DynHttp + '_),
    request: Request,
    (cursor, key): (Option<&Cursor>, &str),
    conditional: bool,
) -> Result<(Option<Validators>, Response), Unpolled> {
    let kept = cursor.and_then(|cursor| cursor.listings.get(key)).cloned();
    let asked = kept.as_ref().filter(|_| conditional);
    let request = request.conditional(
        asked.and_then(|kept| kept.etag.as_deref()),
        asked.and_then(|kept| kept.last_modified.as_deref()),
    );
    let answer = http.answer(request).await.map_err(Unpolled::unreachable)?;
    Ok((kept, answer))
}

#[cfg(test)]
mod tests;
