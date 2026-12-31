//! A GitHub package's versions, read back by a poll, and an owner's
//! packages, listed whole, through Lunarlight's client (ADR-0149).

use herald_core::Owner;
use herald_kinds::Unpolled;
use herald_wire::Reading;
use jiff::Timestamp;
use lunarlight_forge::{Error, Judged, Limits, List, Listed, Package, run};
use lunarlight_http::{Cursor, DynHttp, Polled, Validators};

use crate::asked::{at, unasked};
use crate::{Forge, Token};

/// The limits of a listing read whole, `page` items a page and `most` in
/// all, each answer read no further than `parse` bytes.
pub(crate) fn whole(most: usize, page: usize, parse: usize) -> Limits {
    Limits::new()
        .answer(parse)
        .page(page)
        .items(most)
        .pages(most.div_ceil(page).saturating_add(1))
}

/// Every item the listing `asked` lists of `what`, through `http`: none
/// where the forge has no such listing or shows none.
///
/// # Errors
///
/// Where the forge cannot be reached, or does not answer with the listing.
pub(crate) async fn every<T: Send>(
    http: &(dyn DynHttp + '_),
    what: &'static str,
    asked: Result<List<T>, Error>,
) -> Result<Option<Listed<T>>, Unpolled> {
    let refused = |error: Error| Unpolled::from(unasked(what, &error));
    run(asked.map_err(refused)?, http).await.map_err(refused)
}

/// Whose packages are asked for on GitHub: the owner `login`, asked at the
/// API `api` with `token`.
#[derive(Clone, Copy)]
pub(crate) struct Holder<'a> {
    pub(crate) api: &'a str,
    pub(crate) token: Option<&'a Token>,
    pub(crate) login: &'a str,
}

impl Holder<'_> {
    /// The owner, as an `account`, asked within `limits`.
    pub(crate) fn owner(
        self,
        account: Owner,
        limits: Limits,
    ) -> Result<lunarlight_forge::Owner, Error> {
        let api = at(Forge::GitHub, self.api, self.token, limits)?;
        match account {
            Owner::Organization => api.organization(self.login),
            Owner::User => api.user(self.login),
        }
    }

    /// The versions of its package `name` of the type `kind`, as an
    /// `account`'s, through `http`: those listed since the poll that left
    /// `validators` and read up to `since`, newest first as GitHub lists
    /// them, or none where it has no such package.
    ///
    /// # Errors
    ///
    /// Where GitHub cannot be reached, or does not answer with the
    /// versions, or the owner or the package names nothing in a URL path.
    pub(crate) async fn versions(
        self,
        http: &(dyn DynHttp + '_),
        (account, kind, name): (Owner, &str, &str),
        (validators, since): (Validators, Option<Timestamp>),
        reading: Reading,
    ) -> Result<Option<Polled<Judged<Package>>>, Unpolled> {
        let limits = Limits::new()
            .answer(reading.parse)
            .page(reading.page)
            .stop_outside();
        let before = Cursor::new(validators, since, Vec::new());
        let refused = |error: Error| Unpolled::from(unasked(Forge::GitHub.api().versions, &error));
        let asked = self
            .owner(account, limits)
            .and_then(|owner| owner.package_versions(kind, name))
            .map_err(refused)?;
        let poll = asked.newest_first().read_back(before, reading.pages);
        run(poll.every(), http).await.map_err(refused)
    }
}

/// When `package`, read of `what`, was published.
///
/// # Errors
///
/// Where the forge does not say.
pub(crate) fn published(what: &str, package: &Package) -> Result<Timestamp, Unpolled> {
    package.created().ok_or_else(|| {
        Unpolled::Unreadable(format!(
            "{what} name no time {} was published",
            package.name()
        ))
    })
}
