//! The newest entries the instance's feeds list, read as each feed's page
//! is, one read of the store a feed: each public event's envelope, never a
//! tombstone, newest first and each event once (ADR-0141).

use std::collections::BTreeSet;

use herald_core::DestinationName;
use herald_pages::Told;
use herald_peers::feed::{Shown, shown};
use herald_ports::{Published as _, Store};

use super::super::Serving;

/// The newest `most` entries the feeds named `names` list, newest first,
/// each event once; a feed the store cannot read tells nothing.
pub(super) async fn told<S: Store, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    names: &[&str],
    most: usize,
) -> Vec<Told> {
    if most == 0 {
        return Vec::new();
    }
    let mut found = Vec::new();
    for name in names {
        let destination = DestinationName::new(*name);
        let Ok(Some(kept)) = serving.ports.store.published().feed(&destination).await else {
            continue;
        };
        let (items, _) = kept.value.page(None, most);
        found.extend(
            items
                .into_iter()
                .filter_map(|item| Some((*name, shown(&item.envelope)?))),
        );
    }
    found.sort_by(|(_, one), (_, other)| other.occurred.cmp(&one.occurred));
    let mut seen = BTreeSet::new();
    found
        .into_iter()
        .filter(|(_, entry)| seen.insert(entry.identity.clone()))
        .take(most)
        .map(|(feed, entry)| told_of(feed, entry))
        .collect()
}

/// `entry`, listed by the feed `feed`, as the page tells it.
pub(super) fn told_of(feed: &str, entry: Shown) -> Told {
    Told {
        feed: feed.to_owned(),
        project: entry.project,
        title: entry.title,
        occurred: entry.occurred,
        link: entry.link,
        notes: entry.body,
    }
}
