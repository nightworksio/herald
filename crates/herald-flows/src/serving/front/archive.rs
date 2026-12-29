//! Each feed's archive under the base: its public entries a page at a
//! time, read as the feed's own page at `/v1/feeds/<name>?before=` reads
//! them, served where the page at the root is (ADR-0141).

use herald_core::{DestinationName, media, status};
use herald_pages::{Archive, FRONT_HEADERS};
use herald_peers::feed::shown;
use herald_ports::{Published as _, Store};

use super::super::discovery::{feeds, instance};
use super::super::feeds::cursor;
use super::super::replies::{Answered, headed, missing, refusal, replied};
use super::super::{Inbound, Serving};
use super::announced::told_of;

/// The page of the archive of the feed `named`, the first the discovery
/// document lists where it names none, as `inbound` asks for it.
pub(in crate::serving) async fn archived<S: Store, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
    named: Option<&str>,
) -> Answered {
    let Some(instance) = instance(serving, inbound.host()) else {
        return missing("such page");
    };
    let listed = feeds(serving);
    let wanted = named.or_else(|| listed.first().copied());
    let Some((feed, listing)) = wanted.and_then(|wanted| {
        serving.connected.routes.iter().find_map(|(route, _)| {
            let listing = route.reached.feeds()?;
            let name = route.config.route.destination.as_str();
            (name == wanted).then_some((name, listing))
        })
    }) else {
        return missing("such page");
    };
    let destination = DestinationName::new(feed);
    let Ok(before) = cursor(inbound.query) else {
        return missing("such page");
    };
    let kept = match serving.ports.store.published().feed(&destination).await {
        Ok(kept) => kept.map(|kept| kept.value).unwrap_or_default(),
        Err(error) => return refusal(status::UNAVAILABLE, error.to_string()),
    };
    let (items, more) = kept.page(before, listing.feeding.page);
    let page = Archive {
        base: &serving.config.server.base,
        domain: instance.domain,
        feeds: &listed,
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
