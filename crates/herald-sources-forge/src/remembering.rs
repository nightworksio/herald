//! How much a forge source's cursor holds, fitted to the store's records
//! where its options name no bound (ADR-0042, ADR-0128).

use std::num::NonZeroUsize;

use herald_core::Signal;
use herald_kinds::{Bound, Remembers};
use herald_wire::Reading;

use crate::SourceOptions;
use crate::forge::api_of;
use crate::{Forge, ForgeSource};

/// The most bytes a repository's id takes in an identity.
const ID_BYTES: usize = 20;

/// The keys a store lowers for a cursor to fit its records, by which of
/// `pages`, the bound on image tags and `page` it lowers, in that order:
/// `most_packages` bounding the tags a source lists through the API.
const LISTED: [&[&str]; 8] = [
    &[],
    &["page"],
    &["most_packages"],
    &["most_packages", "page"],
    &["pages"],
    &["pages", "page"],
    &["pages", "most_packages"],
    &["pages", "most_packages", "page"],
];

/// The same, `most_tags` bounding the tags a source reads through the
/// registry.
const PULLED: [&[&str]; 8] = [
    &[],
    &["page"],
    &["most_tags"],
    &["most_tags", "page"],
    &["pages"],
    &["pages", "page"],
    &["pages", "most_tags"],
    &["pages", "most_tags", "page"],
];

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
    /// what its options leave unnamed of `pages`, `most_tags` where it reads
    /// images through the registry or else `most_packages`, and `page`, in
    /// that order, and its `remembered` to what fits; nothing where what its
    /// options name cannot fit.
    pub(crate) fn fitted_to(&self, most: usize) -> Option<Self> {
        if self.options.remembered.is_some() {
            return None;
        }
        let fitting = self.remembering().fitting(most);
        let mut options = self.options.clone();
        let mut lowered = [false; 3];
        let forge = self.forge;
        let over = |options: &SourceOptions| options.reading(forge).listed > fitting;
        if over(&options) && options.pages.is_none() {
            options.pages = Some(NonZeroUsize::MIN);
            lowered[0] = true;
        }
        if over(&options) && options.may_take(Signal::Package) && options.pulls() {
            if options.most_tags.is_none() {
                let images = options.packages.len().max(1);
                let rest = options.reading(forge).listed
                    - options.most_tags().get().saturating_mul(images);
                options.most_tags = NonZeroUsize::new(fitting.saturating_sub(rest) / images);
                lowered[1] = options.most_tags.is_some();
            }
        } else if over(&options) && options.most_packages.is_none() && options.may_take_images() {
            let rest = options.reading(forge).listed - options.most_packages().get();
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
        let fitted = Some(chosen(&options, lowered));
        Some(Self {
            options,
            fitted,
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
    let tagged = if options.pulls() {
        options.may_take(Signal::Package) && options.most_tags.is_none()
    } else {
        options.may_take_images() && options.most_packages.is_none()
    };
    chosen(
        options,
        [options.pages.is_none(), tagged, options.page.is_none()],
    )
}

/// The keys of `options` that `taken` marks, of `pages`, its bound on image
/// tags and `page`.
fn chosen(options: &SourceOptions, taken: [bool; 3]) -> &'static [&'static str] {
    let at = taken
        .into_iter()
        .fold(0, |at, taken| at * 2 + usize::from(taken));
    let keys = if options.pulls() { &PULLED } else { &LISTED };
    keys.get(at).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests;
