//! The status page a config serves where its host cannot serve it
//! (ADR-0099, ADR-0002).

use herald_config::{Config, StatusAccess};

use super::{Gap, Layer, gap};

/// The gap of a page served through a proxy where `layer` names no
/// request's peer address, so no request is known to come from the proxy.
pub(super) fn proxied(config: &Config, layer: &Layer, gaps: &mut Vec<Gap>) {
    let status = &config.status;
    if status.serve && matches!(status.access, StatusAccess::Proxy(_)) && !layer.peers {
        gaps.push(gap(
            "the status page through an authenticating proxy",
            "status.access".to_owned(),
            format!(
                "access = \"proxy\" takes a viewer only from a request whose peer address [status.proxy] from names, and only herald server names one, which does not run on the {} layer, so the page is refused here",
                layer.name
            ),
        ));
    }
}

/// The gap of a page served by link or by sign-in where the store keeps no
/// records, so it holds no key to sign a link or a viewer's cookie under
/// (ADR-0099 decision 6).
pub(super) fn keyless(config: &Config, gaps: &mut Vec<Gap>) {
    let status = &config.status;
    let (what, signed) = match status.access {
        StatusAccess::Link => ("the status page by link", "a link"),
        StatusAccess::SignIn(_) => ("the status page by sign-in", "a viewer's cookie"),
        StatusAccess::Proxy(_) => return,
    };
    if status.serve {
        gaps.push(gap(
            what,
            "status.access".to_owned(),
            format!("the markers store keeps no records, so it holds no key to sign {signed} under; set access = \"proxy\", or choose a store that keeps records"),
        ));
    }
}
