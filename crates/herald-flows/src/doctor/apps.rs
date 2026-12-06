//! The kinds the config declares that no route takes, so an app's event of
//! one is announced nowhere (ADR-0121).

use herald_config::Config;
use herald_core::KindSpecs;

/// A note for each kind the config declares that no route takes: an app's
/// event of it is answered 422 and announced nowhere.
pub(super) fn unrouted(config: &Config, notes: &mut Vec<String>) {
    let shipped = KindSpecs::default();
    for kind in config
        .kinds
        .iter()
        .map(|spec| &spec.kind)
        .filter(|kind| shipped.get(kind).is_none())
    {
        let taken = config
            .routes
            .iter()
            .any(|route| route.taken.contains(kind) && config.places(route, kind));
        if !taken {
            notes.push(format!(
                "No route takes {kind} events, which [kinds.{kind}] declares, so an app's event of the kind is answered 422 and announced nowhere; give a route that takes it, or remove the kind."
            ));
        }
    }
}
