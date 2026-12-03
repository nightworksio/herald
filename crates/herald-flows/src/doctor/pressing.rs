//! What doctor says of the buttons a route posts that act: a press reaches
//! herald only where the layer carries its destination's interactions, at
//! herald's endpoint or over a session it holds open, and a layer that
//! takes a press re-running a job reads a write credential for it; a
//! source approving as the person says where they sign in, what their
//! token reaches and how long it lasts (ADR-0098, ADR-0109), and one
//! approving as herald which bot it approves as (ADR-0111); and a route
//! that tells a press's step
//! in a line its channel shows, or in none (ADR-0108).

use herald_config::Config;
use herald_core::{Act, ActLine, SourceName};
use herald_kinds::{Carried, Source};

use super::{Findings, Gap, Layer, gap};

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

/// A note for each source of `config` whose Approve approves as the person
/// who presses it, naming where they sign in, what their token reaches and
/// how long it lasts (ADR-0098 decision 7, ADR-0109), or as herald's bot
/// (ADR-0111); a mistake for each source a route offers Review on that
/// approves as herald with no bot token.
pub(super) fn approving(config: &Config, findings: &mut Findings) {
    for (name, source) in &config.sources {
        if let Some(approver) = source.bot_approver(None) {
            let told = approver.noted();
            if approver.approving().token.is_some() {
                findings.notes.push(format!(
                    "Approve on the post of a pull request the source {} reads approves it as herald: {told}",
                    name.as_str(),
                ));
            } else if reviewed(config, (name, source)) {
                findings
                    .mistakes
                    .push(format!("The source {}: {told}", name.as_str()));
            }
            continue;
        }
        let told = match (source.approver(None), source.token_approver(None)) {
            (Some(approver), _) => approver.noted(),
            (None, Some(approver)) => approver.noted(),
            (None, None) => continue,
        };
        findings.notes.push(format!(
            "Approve on the post of a pull request the source {} reads approves it in the presser's name: {told}",
            name.as_str(),
        ));
    }
}

/// Whether a route of `config` offers Review on the posts of the source
/// `name`, whether the route names the source or the source names the
/// route.
fn reviewed(config: &Config, (name, source): (&SourceName, &Source)) -> bool {
    config.routes.iter().any(|route| {
        (route.route.filter.sources.contains(name) || source.names_route(&route.route.id))
            && route
                .route
                .delivery
                .act
                .as_ref()
                .is_some_and(|act| act.acts.contains(&Act::Review))
    })
}

/// A note for each route of `config` that tells a press's step in a line
/// its channel shows, or in none (ADR-0108).
pub(super) fn telling(config: &Config, notes: &mut Vec<String>) {
    for route in &config.routes {
        let Some(act) = &route.route.delivery.act else {
            continue;
        };
        let id = route.route.id.as_str();
        match act.line {
            ActLine::Channel => notes.push(format!(
                "The route {id} tells each step a press takes in a line its channel shows (act_line = \"channel\"); act_line = \"thread\" keeps the line in the post's thread, and \"none\" posts none."
            )),
            ActLine::None => notes.push(format!(
                "The route {id} posts no line telling a step a press takes (act_line = \"none\"), so only the presser learns what their press did."
            )),
            ActLine::Thread | ActLine::Reply => {}
        }
    }
}

/// A note for each route of `config` whose Re-run `layer` takes presses of,
/// naming that the layer reads a write credential for them.
pub(super) fn writing(config: &Config, layer: &Layer, notes: &mut Vec<String>) {
    if !layer.endpoint && !layer.sessions {
        return;
    }
    for route in &config.routes {
        let reruns = route
            .route
            .delivery
            .act
            .as_ref()
            .is_some_and(|act| act.acts.contains(&Act::Rerun));
        if reruns {
            notes.push(format!(
                "The route {} re-runs a job on a press, so the {} layer reads the write credential of the source reading the pull request at each Done press that passes its checks.",
                route.route.id.as_str(),
                layer.name
            ));
        }
    }
}
