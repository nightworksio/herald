//! Each feed's archive under the base: its public entries a page at a
//! time, read as the feed's own page at `/v1/feeds/<name>?before=` reads
//! them, served where the page at the root is (ADR-0141).

use herald_config::Root;
use herald_core::{DestinationName, Escaping, allowed, media, status};
use herald_pages::{Archive, FRONT_HEADERS, RELEASES};
use herald_peers::feed::shown;
use herald_ports::{Published as _, Store};

use super::super::discovery::{feeds, instance};
use super::super::feeds::cursor;
use super::super::replies::{Answered, headed, missing, refusal, replied, unmethodical};
use super::super::{Inbound, Serving};
use super::announced::told_of;

/// The archive `path` asks for, where it is one: the first feed's at
/// [`RELEASES`], or the named feed's beneath it, its name escaped.
pub(in crate::serving) fn asked(path: &str) -> Option<Option<&str>> {
    match path.strip_prefix(RELEASES)? {
        "" => Some(None),
        rest => rest.strip_prefix('/').map(Some),
    }
}

/// The page of the archive of the feed `name`, the first the discovery
/// document lists where none is named, as `inbound` asks for it.
pub(in crate::serving) async fn archived<S: Store, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
    name: Option<&str>,
) -> Answered {
    if !matches!(serving.config.server.root, Root::Page { .. }) {
        return missing("such page");
    }
    if inbound.method != "GET" {
        return unmethodical(allowed::GET);
    }
    let Some(instance) = instance(serving, inbound.host()) else {
        return missing("such page");
    };
    let names = feeds(serving);
    let wanted = match name {
        Some(name) => Escaping::UNRESERVED.unescape(name),
        None => names.first().map(|first| (*first).to_owned()),
    };
    let Some(feed) =
        wanted.and_then(|wanted| names.iter().copied().find(|listed| *listed == wanted))
    else {
        return missing("such page");
    };
    let destination = DestinationName::new(feed);
    let Some(fed) = serving
        .connected
        .routes
        .iter()
        .filter(|(route, _)| route.config.route.destination == destination)
        .find_map(|(route, _)| route.reached.feeds())
    else {
        return missing("such page");
    };
    let Ok(before) = cursor(inbound.query) else {
        return missing("such page");
    };
    let kept = match serving.ports.store.published().feed(&destination).await {
        Ok(kept) => kept.map(|kept| kept.value).unwrap_or_default(),
        Err(error) => return refusal(status::UNAVAILABLE, error.to_string()),
    };
    let (items, more) = kept.page(before, fed.feeding.page);
    let page = Archive {
        base: &serving.config.server.base,
        domain: instance.domain,
        feeds: &names,
        feed,
        json: instance.feed(feed),
        told: items
            .iter()
            .filter_map(|item| Some(told_of(feed, shown(&item.envelope)?)))
            .collect(),
        older: items.last().filter(|_| more).map(|item| item.sequence),
    };
    headed(
        replied(status::OK, media::HTML, page.html()),
        &FRONT_HEADERS,
    )
}
