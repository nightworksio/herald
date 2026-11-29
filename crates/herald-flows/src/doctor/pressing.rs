//! What doctor says of the buttons a route posts that act: a press reaches
//! herald only where the layer carries its destination's interactions, at
//! herald's endpoint or over a session it holds open (ADR-0098).

use herald_config::Config;
use herald_kinds::Carried;

use super::{Gap, Layer, gap};

/// How a press on a destination whose interactions are posted reaches
/// herald.
const POSTED: &str = "at its endpoint";

/// How a press on a destination whose interactions ride a session reaches
/// herald.
const HELD: &str = "over a session herald holds open";

/// Each route of `config` whose buttons that act `layer` takes no press of.
pub(super) fn unpressed(config: &Config, layer: &Layer, gaps: &mut Vec<Gap>) {
    for (index, route) in config.routes.iter().enumerate() {
        if route.route.delivery.act.is_none() {
            continue;
        }
        let destination = &route.route.destination;
        let carried = config
            .destinations
            .get(destination)
            .and_then(|destination| destination.carried());
        let unreached = match carried {
            Some(Carried { posted: true, .. }) if !layer.endpoint => Some(POSTED),
            Some(Carried { posted: false, .. }) if !layer.sessions => Some(HELD),
            _ => None,
        };
        if let Some(how) = unreached {
            gaps.push(gap(
                "the buttons that act",
                format!("routes[{index}].act"),
                format!(
                    "a press on {} reaches herald {how}, which this layer has none of; run herald where it does",
                    destination.as_str()
                ),
            ));
        }
    }
}
