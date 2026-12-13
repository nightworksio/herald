//! How much a forge source's cursor holds, fitted to the store's records
//! where its options name no bound (ADR-0042, ADR-0128).

use std::num::NonZeroUsize;

use herald_kinds::{Bound, Remembers};
use herald_wire::Reading;

use crate::SourceOptions;
use crate::forge::api_of;
use crate::{Forge, ForgeSource};

/// The most bytes a repository's id takes in an identity.
const ID_BYTES: usize = 20;

/// The keys a store lowers, in the order it lowers them, for a cursor to
/// fit its records.
const LOWERED: [&str; 3] = ["pages", "most_packages", "page"];

impl ForgeSource {
    /// How much its cursor holds: every identity a poll records of the
    /// listings that tell an item by its identity alone, and at least the
    /// newest [`Reading::REMEMBERED`].
    pub(crate) fn remembering(&self) -> Remembers {
        let bound = if self.fitted.is_some() {
            Bound::Fitted
        } else if self.options.remembered.is_some() {
            Bound::Named
        } else {
            Bound::Default
        };
        Remembers {
            identities: self.options.reading(self.forge).remembered,
            each: each(self.forge, &self.options),
            key: "remembered",
            bound,
            per: 1,
            beside: 0,
            besides: self.fitted.unwrap_or(lowering(&self.options)),
            every: false,
        }
    }

    /// It, its cursor fitted to records of at most `most` bytes by lowering
    /// what its options leave unnamed of `pages`, `most_packages` and
    /// `page`, in that order, and its `remembered` to what fits; nothing
    /// where what its options name cannot fit.
    pub(crate) fn fitted_to(&self, most: usize) -> Option<Self> {
        if self.options.remembered.is_some() {
            return None;
        }
        let fitting = self.remembering().fitting(most);
        let mut options = self.options.clone();
        let mut lowered = [false; LOWERED.len()];
        let forge = self.forge;
        let over = |options: &SourceOptions| options.reading(forge).listed > fitting;
        if over(&options) && options.pages.is_none() {
            options.pages = Some(NonZeroUsize::MIN);
            lowered[0] = true;
        }
        if over(&options) && options.most_packages.is_none() && options.may_take_images() {
            let rest = options.reading(self.forge).listed - options.most_packages().get();
            options.most_packages = NonZeroUsize::new(fitting.saturating_sub(rest));
            lowered[1] = options.most_packages.is_some();
        }
        if over(&options) && options.page.is_none() {
            let listings = options
                .identified_listings(self.forge)
                .saturating_mul(options.reading(self.forge).pages);
            options.page = fitting
                .saturating_sub(options.identified_beside())
                .checked_div(listings)
                .and_then(NonZeroUsize::new);
            lowered[2] = options.page.is_some();
        }
        let reading = options.reading(self.forge);
        let remembered = reading
            .listed
            .max(reading.page)
            .max(Reading::REMEMBERED.min(fitting));
        if remembered > fitting {
            return None;
        }
        options.remembered = NonZeroUsize::new(remembered);
        options.check(self.forge).ok()?;
        Some(Self {
            options,
            fitted: Some(chosen(lowered)),
            ..self.clone()
        })
    }
}

/// The most bytes one identity of a source on `forge` with `options` takes
/// in a record: a tag, release or run named under the API's host, or an
/// image's tag named under its registry, the API's address standing for
/// a registry the source does not name.
fn each(forge: Forge, options: &SourceOptions) -> usize {
    let api = api_of(forge, options).len();
    let named = api + 1 + ID_BYTES + 1 + Remembers::NAME;
    let imaged = if options.may_take_images() {
        options.registry.as_deref().map_or(api, str::len)
            + 1
            + Remembers::PATH
            + 1
            + Remembers::NAME
    } else {
        0
    };
    named.max(imaged)
}

/// The keys of `options` a store may lower for its cursor to fit.
fn lowering(options: &SourceOptions) -> &'static [&'static str] {
    chosen([
        options.pages.is_none(),
        options.may_take_images() && options.most_packages.is_none(),
        options.page.is_none(),
    ])
}

/// The keys of [`LOWERED`] that `taken` marks.
const fn chosen(taken: [bool; LOWERED.len()]) -> &'static [&'static str] {
    match taken {
        [true, true, true] => &LOWERED,
        [true, true, false] => &["pages", "most_packages"],
        [true, false, true] => &["pages", "page"],
        [true, false, false] => &["pages"],
        [false, true, true] => &["most_packages", "page"],
        [false, true, false] => &["most_packages"],
        [false, false, true] => &["page"],
        [false, false, false] => &[],
    }
}

#[cfg(test)]
mod tests;
