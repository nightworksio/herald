//! `[store]`: where herald keeps its records and for how long, and whether
//! it keeps what each route needs.

use std::collections::BTreeMap;
use std::ops::Range;

use herald_core::{
    ActivityBounds, Attempts, DestinationName, RecordKind, Retention, SourceName, TemplateName,
};
use herald_kinds::{Bound, ConfiguredStore, Destination, Remembers, Source, StoreKind};
use herald_store_git_branch::GitBranchKind;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::route::Read;
use super::templates::Written;
use super::{Loader, Value, list};
use crate::file::{ActivityFile, Keep, RecordsFile};

impl Loader<'_> {
    pub(super) fn store(
        &mut self,
        value: Option<Value<'_>>,
    ) -> Option<(ConfiguredStore, (Retention, Attempts))> {
        let kinds = self.kinds;
        let at = self.store_at.clone();
        let Some(value) = value else {
            self.error(
                &(0..0),
                &at,
                format!(
                    "choose a store: [store] with kind = one of {}, such as \"{}\" on GitHub Actions",
                    list(&kinds.store_kinds()),
                    GitBranchKind::NAME
                ),
            );
            return None;
        };
        let (kind, span, table) = self.kinded_table(value, &at, &kinds.store_kinds())?;
        self.store_span = span.clone();
        let kind = kinds.store_named(&kind)?;
        if !kind.retained() {
            let store = kind.parse(self, Spanned::new(span.clone(), DeValue::Table(table)))?;
            return self
                .coherent(store, &span)
                .map(|store| (store, Default::default()));
        }
        let (rest, records) = kept(span.clone(), table);
        let kept = self.records(records);
        let store = kind.parse(self, rest)?;
        Some((self.coherent(store, &span)?, kept?))
    }

    /// `store`, where its options hold together; refused at `span`
    /// otherwise.
    fn coherent(&mut self, store: ConfiguredStore, span: &Range<usize>) -> Option<ConfiguredStore> {
        match store.checked() {
            Ok(()) => Some(store),
            Err((key, why)) => {
                self.error(span, &format!("store.{key}"), why);
                None
            }
        }
    }

    fn records(&mut self, records: Value<'_>) -> Option<(Retention, Attempts)> {
        let at = self.store_at.clone();
        let file = self.typed::<RecordsFile>(records, &at)?;
        let defaults = Retention::default();
        let activity = self.activity(&file);
        let deliveries = file.deliveries.map_or(defaults.deliveries, |kept| {
            if kept.get_ref().0 < Retention::LONGEST_RETRY {
                self.error(
                    &kept.span(),
                    &format!("{at}.keep_deliveries"),
                    format!(
                        "keep a delivery's id at least \"{}d\", longer than any sender goes on retrying it",
                        Retention::LONGEST_RETRY.as_hours() / 24
                    ),
                );
            }
            kept.into_inner().0
        });
        let retention = Retention {
            deliveries,
            ledger: file.ledger.map_or(defaults.ledger, Keep::kept),
            notes: file.notes.map_or(defaults.notes, Keep::kept),
            decisions: file.decisions.map_or(defaults.decisions, Keep::kept),
            pulls: file.pulls.map_or(defaults.pulls, Keep::kept),
            activity,
        };
        Some((retention, file.attempts.unwrap_or_default()))
    }

    /// How much of what herald did `file` keeps, where it keeps any, each
    /// within its bounds (ADR-0099).
    fn activity(&mut self, file: &RecordsFile) -> Option<ActivityBounds> {
        let kept = file
            .keep_activity
            .as_ref()
            .map_or(ActivityBounds::KEPT, |kept| {
                if kept.get_ref().0 > ActivityBounds::KEPT_ALLOWED {
                    self.error(
                        &kept.span(),
                        &format!("{}.keep_activity", self.store_at),
                        format!(
                            "keep_activity is at most \"{}d\"; shorten it",
                            ActivityBounds::KEPT_ALLOWED.as_hours() / 24
                        ),
                    );
                }
                kept.get_ref().0
            });
        let (span, table) = match file
            .activity
            .as_ref()
            .map(|activity| (activity.span(), *activity.get_ref()))
        {
            Some((_, ActivityFile::Kept(false))) => return None,
            None | Some((_, ActivityFile::Kept(true))) => {
                return Some(ActivityBounds {
                    kept,
                    ..ActivityBounds::default()
                });
            }
            Some((span, ActivityFile::Bounded(table))) => (span, table),
        };
        let most = table.most.unwrap_or(ActivityBounds::MOST);
        if !(1..=ActivityBounds::MOST_ALLOWED).contains(&most) {
            self.error(
                &span,
                &format!("{}.activity.most", self.store_at),
                format!(
                    "a day keeps from 1 to {} entries; give most within them",
                    ActivityBounds::MOST_ALLOWED
                ),
            );
        }
        let refusals_every = table
            .refusals_every
            .map_or(ActivityBounds::REFUSALS_EVERY, |every| every.0);
        let allowed = ActivityBounds::REFUSALS_EVERY..=ActivityBounds::REFUSALS_EVERY_LONGEST;
        if !allowed.contains(&refusals_every) {
            self.error(
                &span,
                &format!("{}.activity.refusals_every", self.store_at),
                format!(
                    "refused requests are written from once every \"{}m\" to once every \"{}h\"; give refusals_every within them",
                    ActivityBounds::REFUSALS_EVERY.as_mins(),
                    ActivityBounds::REFUSALS_EVERY_LONGEST.as_hours()
                ),
            );
        }
        Some(ActivityBounds {
            most,
            kept,
            refusals_every,
        })
    }

    /// Whether every route that reaches followers or subscribers has a store
    /// that keeps them.
    /// Whether the store keeps what each destination and route needs it
    /// to: subscriptions, what commands answer with, and offers.
    pub(super) fn kept(
        &mut self,
        store: Option<&ConfiguredStore>,
        destinations: &BTreeMap<DestinationName, (Destination, Range<usize>)>,
        (routes, templates): (&[Read], &BTreeMap<TemplateName, Written>),
    ) {
        self.followed(store, destinations, routes);
        self.answered(store, destinations, templates);
        self.offered(store, routes);
        self.quieted(store, routes);
    }

    /// Whether the store keeps the records each route with quiet hours
    /// holds what comes in them in (ADR-0096 decision 7).
    fn quieted(&mut self, store: Option<&ConfiguredStore>, routes: &[Read]) {
        let Some(store) = store.filter(|store| store.reads_posts()) else {
            return;
        };
        let keeping: Vec<&str> = self
            .kinds
            .store_kinds()
            .into_iter()
            .filter(|kind| *kind != store.kind())
            .collect();
        for read in routes
            .iter()
            .filter(|read| read.config.route.delivery.quiet.is_some())
        {
            self.error(
                &read.id_span,
                &format!("{}.quiet", read.path),
                format!(
                    "the {} store keeps no records, so it holds nothing for quiet hours; choose a store that keeps records, {}, or remove quiet",
                    store.kind(),
                    list(&keeping)
                ),
            );
        }
    }

    /// Whether the store keeps the offers each route that acts writes
    /// (ADR-0098).
    fn offered(&mut self, store: Option<&ConfiguredStore>, routes: &[Read]) {
        let Some(store) = store.filter(|store| !store.keeps_actions()) else {
            return;
        };
        for read in routes
            .iter()
            .filter(|read| read.config.route.delivery.act.is_some())
        {
            self.error(
                &read.id_span,
                &format!("{}.act", read.path),
                format!(
                    "the {} store keeps no records, so it keeps no offer a press could name; choose a store that keeps records, or drop act",
                    store.kind()
                ),
            );
        }
    }

    fn followed(
        &mut self,
        store: Option<&ConfiguredStore>,
        destinations: &BTreeMap<DestinationName, (Destination, Range<usize>)>,
        routes: &[Read],
    ) {
        let Some(store) = store else {
            return;
        };
        let elsewhere = |kind| {
            store.kept_by(kind).unwrap_or_else(|| {
                format!(
                    "give a store that keeps them, such as \"{}\"",
                    GitBranchKind::NAME
                )
            })
        };
        for read in routes {
            let route = &read.config.route;
            let follows = destinations
                .get(&route.destination)
                .is_some_and(|(destination, _)| destination.acts());
            if (follows || route.delivery.mentions.subscribers)
                && !store.keeps(RecordKind::Subscriptions)
            {
                self.error(
                    &read.id_span,
                    &read.path,
                    format!(
                        "the {} store keeps no subscriptions, so this route has no followers or subscribers to reach; {}",
                        store.kind(),
                        elsewhere(RecordKind::Subscriptions)
                    ),
                );
            } else if follows && !store.keeps(RecordKind::Notes) {
                self.error(
                    &read.id_span,
                    &read.path,
                    format!(
                        "the {} store keeps no notes, which this route's actor serves its announcements as; {}",
                        store.kind(),
                        elsewhere(RecordKind::Notes)
                    ),
                );
            }
        }
    }

    /// Whether the store keeps the cursor of every source, where `[peers]`
    /// names `peers` instances, each whose options name no bound fitted to
    /// the most the store's records hold (ADR-0042, ADR-0128).
    pub(super) fn remembering(
        &mut self,
        (store, peers): (Option<&ConfiguredStore>, usize),
        (sources, spans): (
            &mut BTreeMap<SourceName, Source>,
            &BTreeMap<SourceName, Range<usize>>,
        ),
    ) {
        let Some(store) = store else {
            return;
        };
        for (name, source) in sources.iter_mut() {
            let Some(remembers) = source.remembers(peers) else {
                continue;
            };
            let span = spans.get(name).cloned().unwrap_or_default();
            let path = format!("sources.{}.{}", name.as_str(), remembers.key);
            if store.reads_posts() {
                if !remembers.every {
                    continue;
                }
                self.error(
                    &span,
                    &path,
                    format!(
                        "the {} store keeps no cursor, and this source remembers every identity it lists; give a store that keeps records, such as \"{}\"",
                        store.kind(),
                        GitBranchKind::NAME
                    ),
                );
                continue;
            }
            let Some(most) = store.most_record().filter(|most| !remembers.fits(*most)) else {
                continue;
            };
            let fitting = remembers.named(most);
            match (remembers.bound == Bound::Default)
                .then(|| source.fitted(most, peers))
                .flatten()
            {
                Some(fitted) => *source = fitted,
                None => self.error(
                    &span,
                    &path,
                    format!(
                        "the {} store keeps at most {most} bytes in a record, and this source's cursor may take {} remembering {} identities; {}, or give a store that keeps more",
                        store.kind(),
                        remembers.bytes(),
                        remembers.identities,
                        remedy(&remembers, fitting),
                    ),
                ),
            }
        }
    }
}

/// What makes a cursor `remembers` describes fit where `key` may name at
/// most `fitting`.
fn remedy(remembers: &Remembers, fitting: usize) -> String {
    let lowered = remembers.besides.join(" or ");
    match (fitting, lowered.is_empty()) {
        (_, true) => format!("make {} at most {fitting}", remembers.key),
        (0, false) => format!("lower {lowered}"),
        (_, false) => format!(
            "make {} at most {fitting}, or lower {lowered}",
            remembers.key
        ),
    }
}

/// `options`, a store's table written at `span`, apart from how long it
/// keeps what herald records.
fn kept(span: Range<usize>, mut options: DeTable<'_>) -> (Value<'_>, Value<'_>) {
    let mut records = DeTable::new();
    for key in RecordsFile::KEYS {
        if let Some((name, value)) = options.remove_entry(key) {
            records.insert(name, value);
        }
    }
    (
        Spanned::new(span.clone(), DeValue::Table(options)),
        Spanned::new(span, DeValue::Table(records)),
    )
}
