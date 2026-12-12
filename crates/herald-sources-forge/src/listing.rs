//! A repository's listing a poll asks under the validators it keeps, and the
//! names a kind's deliveries and listings are read as on each forge.

use herald_core::{Cursor, Validators};
use herald_kinds::Unpolled;
use herald_ports::{DynHttp, Erased, Http as _, Request, Response};
use jiff::Timestamp;

use crate::forge::validators;
use crate::limited::checked;
use crate::paging::{Back, Further, Held, Stamp, UPDATED_AT, back};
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
    read: Back,
}

impl Asked {
    /// The listing at `path` of `origin`, read as `what`, asked through
    /// `http` with `token`, conditional on what `cursor` keeps under `key`,
    /// and read back as far as `cursor` says, each item dated by when it
    /// was last changed (ADR-0128).
    pub(crate) async fn asked(
        http: &Erased<'_, dyn DynHttp + '_>,
        (origin, token): (&Origin, Option<&Token>),
        (path, what): (&str, &'static str),
        (cursor, key): (Option<&Cursor>, &str),
    ) -> Result<Self, Unpolled> {
        let request = origin.get(path, token)?;
        let url = request.url.expose();
        let (kept, first) = first(http, request, (cursor, key)).await?;
        let since = cursor.and_then(|cursor| cursor.reached.get(key).copied());
        let parse = origin.reading().parse;
        let numbered = |number: usize| origin.get(&format!("{path}&page={number}"), token);
        let held =
            |page: &Response| Held::dated((Stamp::listed(UPDATED_AT), parse), &page.body, since);
        let further = Further::of(origin, token, what);
        let read = back(
            http,
            further,
            ((first, url), since.is_some()),
            &numbered,
            &held,
        )
        .await?;
        Ok(Self {
            forge: origin.forge(),
            kept,
            reached: since,
            read,
        })
    }

    /// The listing `request` asks of `forge` through `http`, conditional on
    /// what `cursor` keeps under `key`: its first page alone.
    pub(crate) async fn requested(
        http: &Erased<'_, dyn DynHttp + '_>,
        (forge, request): (Forge, Request),
        (cursor, key): (Option<&Cursor>, &str),
    ) -> Result<Self, Unpolled> {
        let (kept, answer) = first(http, request, (cursor, key)).await?;
        Ok(Self {
            forge,
            kept,
            reached: None,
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
            bodies.push(page.body.as_slice());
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
        let newest = self.changed().then_some(self.read.newest).flatten();
        found.reaching(key, (newest, self.reached), self.read.cut)
    }
}

/// The validators `cursor` keeps under `key`, and the answer to `request`
/// asked through `http` conditional on them.
async fn first(
    http: &Erased<'_, dyn DynHttp + '_>,
    request: Request,
    (cursor, key): (Option<&Cursor>, &str),
) -> Result<(Option<Validators>, Response), Unpolled> {
    let kept = cursor.and_then(|cursor| cursor.listings.get(key)).cloned();
    let request = request.conditional(
        kept.as_ref().and_then(|kept| kept.etag.as_deref()),
        kept.as_ref().and_then(|kept| kept.last_modified.as_deref()),
    );
    let answer = http.send(request).await.map_err(Unpolled::unreachable)?;
    Ok((kept, answer))
}

#[cfg(test)]
mod tests;
