//! What a marker key derived from a destination's credential costs where
//! herald reads markers back (ADR-0011).

use herald_config::{Config, RouteConfig};
use herald_core::Pinning;

use super::listed;

/// What a marker key derived from each destination's credential costs
/// where herald reads markers back: on the markers store, on each route
/// whose destination reads back a step a run stopped in before recording
/// it, and on each route that finds its earlier pin by its marker
/// (ADR-0011).
pub(super) fn derived(config: &Config, notes: &mut Vec<String>) {
    if config.marker_key.is_some() {
        return;
    }
    let mut costs = Vec::new();
    if config.store.reads_posts() {
        costs.push(
            "the markers store can post again an announcement made before the rotation".to_owned(),
        );
    } else {
        resumed(config, &mut costs);
    }
    let pinning = ids(config, |route| {
        route.route.delivery.pin == Some(Pinning::Markers)
    });
    match pinning.as_slice() {
        [] => {}
        [route] => costs.push(format!(
            "the route {route} leaves its pin from before the rotation pinned, as pin = \"markers\" finds that pin by its marker"
        )),
        routes => costs.push(format!(
            "the routes {} leave their pins from before the rotation pinned, as pin = \"markers\" finds those pins by their markers",
            listed(routes, "and")
        )),
    }
    if !costs.is_empty() {
        notes.push(format!(
            "Each post's markers are keyed by its destination's credential, as no [markers] key is set. Rotating that credential forgets every earlier marker, so {}. Set [markers] key = {{ secret = \"HERALD_MARKER_SECRET\" }} to keep them.",
            costs.join(", and ")
        ));
    }
}

/// The id of each route of `config` that `taking` takes.
fn ids(config: &Config, taking: impl Fn(&RouteConfig) -> bool) -> Vec<&str> {
    config
        .routes
        .iter()
        .filter(|&route| taking(route))
        .map(|route| route.route.id.as_str())
        .collect()
}

/// What a derived marker key costs a store that keeps records: a step a run
/// stopped in before recording it is read back from the route's posts by
/// its marker where the next run resumes it, and posted again where a
/// rotation in between left that marker unknown.
fn resumed(config: &Config, costs: &mut Vec<String>) {
    let reading = ids(config, |route| route.profile.features.reads_back);
    match reading.as_slice() {
        [] => {}
        [route] => costs.push(format!(
            "a step a run stopped in before recording it is taken again on the route {route} where a run after the rotation resumes it, as that run looks for the step by its marker"
        )),
        routes => costs.push(format!(
            "a step a run stopped in before recording it is taken again on the routes {} where a run after the rotation resumes it, as that run looks for the step by its marker",
            listed(routes, "and")
        )),
    }
}
