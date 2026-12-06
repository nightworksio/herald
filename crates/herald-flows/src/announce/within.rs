//! An event announced to the routes it reaches, what each did kept as its
//! project's latest announcement now or by the caller (ADR-0025,
//! ADR-0133).

use futures_util::stream::{self, StreamExt};
use herald_config::Config;
use herald_core::{Event, RouteId, SourceName, Visibility};
use herald_ports::{Clock, Http, Signer, Store};

use super::latest::landed;
use super::{
    Announced, Outcome, Ports, Run, Within, at_once, kept_latest, offers, routed, sealed, zoning,
};
use crate::acting::acting;
use crate::prepare::{Connected, PreparedRoute};

/// Why an event of a private kind reaches no route that says nothing of
/// whether its place is private.
const UNPLACED: &str = "the event's kind belongs in private places, and the route says nothing of whether its place is private";

/// Each event a run announced whose routes' record of what its project
/// last announced the run keeps itself, once for them all: the event, and
/// the routes it was sent on or had been.
pub(crate) type Later = Vec<(Event, Vec<RouteId>)>;

/// The routes of `connected` an event of `source` may reach: those
/// `within` names and `bound` lets through, where either names any, that
/// name `source` or the owner's member `within` names reaches.
fn reachable<'c, H>(
    connected: &'c Connected<H>,
    (within, bound): (Within<'_>, Option<&[RouteId]>),
    source: &SourceName,
) -> Vec<&'c (PreparedRoute, H)> {
    connected
        .routes
        .iter()
        .filter(|(route, _)| {
            let route = &route.config.route;
            let sourced = route.filter.sources.contains(source);
            within
                .routes
                .is_none_or(|routes| routes.contains(&route.id))
                && bound.is_none_or(|routes| routes.contains(&route.id))
                && within
                    .reach
                    .map_or(sourced, |reach| reach.reaches(&route.id, sourced))
        })
        .collect()
}

/// [`announce`](super::announce), to the routes `within` names alone where it names any: the
/// routes an app may announce to (ADR-0007), or those an owner's member
/// names beside or in place of its source's; and to the `private` routes
/// alone where the event is not public, or is an owner's member's and says
/// nothing of who may see it, and `[doctor] private_to_public` refuses
/// (ADR-0029); an event of a private kind is skipped by a route that says
/// nothing of whether its place is private, where `[doctor] private_kinds`
/// refuses. As many routes as `[run] routes` says are announced
/// to at once, one at a time where the store writes one record at a time,
/// and what the project last announced is kept for each route in the
/// file's order (ADR-0025). A route that groups gathers the event into the
/// group of its key, and keeps what each member's project last announced
/// as it announces the group (ADR-0045). A route in its quiet hours holds
/// the event until they end, unless its kind is urgent, it edits a post and
/// the route sends edits, or `within` releases it from them (ADR-0096).
pub async fn announce_within<S: Store, C: Clock, G: Signer, H: Http>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    source: &SourceName,
    event: &Event,
    within: Within<'_>,
    run: &str,
) -> Vec<Announced> {
    announced_within(
        (config, connected, ports),
        (source, event, within),
        run,
        None,
    )
    .await
}

/// [`announce_within`], what each project last announced left in `later`
/// for the caller to keep where it is given (ADR-0133).
pub(crate) async fn announced_within<S: Store, C: Clock, G: Signer, H: Http>(
    (config, connected, ports): (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    (source, event, within): (&SourceName, &Event, Within<'_>),
    run: &str,
    later: Option<&mut Later>,
) -> Vec<Announced> {
    let event = &event.clone().through(source);
    let visibility = visible(event, &within);
    let seen = visibility.unwrap_or(Visibility::Public);
    let bound = visibility.and_then(|visibility| crate::poll::bounded(config, visibility));
    let reachable = reachable(connected, (within, bound.as_deref()), source);
    let zoned = zoning::zoned((config, connected, ports), (source, event), &reachable).await;
    let taking = zoned
        .taking(reachable, within, (source, event))
        .heard(&connected.heard, (source, event, seen));
    let now = ports.clock.now();
    let ruled = &offers::ruled((config, connected), source, event);
    let chatted = offers::chatted(config, event, ruled.as_ref());
    let outcomes: Vec<Outcome> =
        stream::iter(taking.iter().map(|&((route, http), event)| async move {
            if !config.places(&route.config, event.kind()) {
                return Outcome::Skipped(UNPLACED.to_owned());
            }
            let route = match acting(
                (connected, ports.store, now),
                route,
                (source, event.project()),
            )
            .await
            {
                Ok(route) => route,
                Err(outcome) => return outcome,
            };
            let running = Run {
                ports,
                route: &route,
                kinds: &config.kinds,
                http,
                holder: run,
                lease: config.announce.lease,
                seen,
                view: within.view,
                advised: within.advised.contains(&route.config.route.id),
                ruled: ruled.as_ref(),
                chatted,
            };
            routed::announced_on(&running, config, (source, within), event).await
        }))
        .buffered(at_once(ports.store, config.run.routes).get())
        .collect()
        .await;
    let mut announced = Vec::new();
    let mut latest = Vec::new();
    for (((route, _), _), outcome) in taking.into_iter().zip(outcomes) {
        let id = &route.config.route.id;
        let outcome = if event.withdrawn() || route.config.route.delivery.group.is_some() {
            outcome
        } else if later.is_some() {
            if landed(&outcome).is_some() {
                latest.push(id.clone());
            }
            outcome
        } else {
            kept_latest(
                ports.store,
                event,
                id,
                outcome,
                config.announce.latest_attempts,
            )
            .await
        };
        let outcome = if within.advised.contains(id) {
            sealed(outcome)
        } else {
            outcome
        };
        announced.push(Announced {
            route: id.clone(),
            outcome,
        });
    }
    if let Some(later) = later {
        later.push((event.clone(), latest));
    }
    crate::recorded::announced(ports, (source, event, visibility), &announced);
    announced
}

/// Who may see `event`, reaching the routes `within` names: as it says, or
/// private where an owner's member it is of says nothing of it.
fn visible(event: &Event, within: &Within<'_>) -> Option<Visibility> {
    match (event.bounded_by(), within.reach) {
        (Some(visibility), _) => Some(visibility),
        (None, Some(_)) => Some(Visibility::Private),
        (None, None) => None,
    }
}
