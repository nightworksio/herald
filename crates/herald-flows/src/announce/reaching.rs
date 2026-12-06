//! The routes an event may reach, and of an app's routes, those that take
//! its event (ADR-0121).

use herald_config::{App, Config};
use herald_core::{Event, Route, RouteId, SourceName};

use super::Within;
use super::within::visible;
use crate::prepare::{Connected, PreparedRoute};

/// Whether an event of `source` may reach `route`: `within` and `bound`
/// let it through, where either names any, and it names `source` or the
/// owner's member `within` names reaches it.
fn reaches(
    route: &Route,
    (within, bound): (Within<'_>, Option<&[RouteId]>),
    source: &SourceName,
) -> bool {
    let sourced = route.filter.sources.contains(source);
    within
        .routes
        .is_none_or(|routes| routes.contains(&route.id))
        && bound.is_none_or(|routes| routes.contains(&route.id))
        && within
            .reach
            .map_or(sourced, |reach| reach.reaches(&route.id, sourced))
}

/// The routes of `connected` an event of `source` may reach, as
/// [`reaches`] says.
pub(super) fn reachable<'c, H>(
    connected: &'c Connected<H>,
    (within, bound): (Within<'_>, Option<&[RouteId]>),
    source: &SourceName,
) -> Vec<&'c (PreparedRoute, H)> {
    connected
        .routes
        .iter()
        .filter(|(route, _)| reaches(&route.config.route, (within, bound), source))
        .collect()
}

/// Each route the app `name` may announce to, in the order `app` names
/// them, with whether it announces `event` of the app: who may see the
/// event lets it reach the route, the route's filter takes it, and its
/// place may take the event's kind, as [`super::announce_within`] decides
/// (ADR-0015, ADR-0121).
#[must_use]
pub fn app_routes<'a>(
    config: &Config,
    (name, app): (&str, &'a App),
    event: &Event,
) -> Vec<(&'a RouteId, bool)> {
    let source = &SourceName::new(name);
    let event = &event.clone().through(source);
    let within = Within::routes(&app.routes);
    let bound =
        visible(event, &within).and_then(|visibility| crate::poll::bounded(config, visibility));
    app.routes
        .iter()
        .map(|id| {
            let takes = config
                .routes
                .iter()
                .find(|route| route.route.id == *id)
                .is_some_and(|route| {
                    reaches(&route.route, (within, bound.as_deref()), source)
                        && route.route.takes(within.reach, source, event)
                        && config.places(route, event.kind())
                });
            (id, takes)
        })
        .collect()
}

/// Why an event of the app `name` is announced nowhere: no route it may
/// announce to takes it.
#[must_use]
pub fn unrouted_reason(name: &str) -> String {
    format!(
        "no route the app \"{name}\" announces to takes the event, by its kind, its attributes or who may see it, so nothing announces it; give a route that takes it"
    )
}

/// Why `event` names no person that a route of `routes` taking it, and
/// mentioning one person by an attribute of its event, can mention, as
/// each route of `routes` says whether it takes it; none where every such
/// route can (ADR-0115).
#[must_use]
pub fn unmentioned(config: &Config, routes: &[(&RouteId, bool)], event: &Event) -> Option<String> {
    routes
        .iter()
        .filter(|(_, takes)| *takes)
        .filter_map(|(id, _)| config.routes.iter().find(|route| route.route.id == **id))
        .find_map(|route| {
            let attribute = route.route.delivery.mentions.people.as_deref()?;
            config
                .people
                .mentioned(&route.route.destination, (event, attribute))
                .err()
                .map(|why| format!("the route {}: {why}", route.route.id.as_str()))
        })
}
