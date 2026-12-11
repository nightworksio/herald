//! What `/` under herald's base answers on a layer with an endpoint, as
//! `[server] root` says, and where the documents found at the host's root
//! lie under a base (ADR-0141).

use herald_config::{Config, Root};

/// A note naming what `/` under the base answers.
pub(super) fn rooted(config: &Config, notes: &mut Vec<String>) {
    let path = format!("{}/", config.server.base);
    notes.push(match &config.server.root {
        Root::Page { entries: 0 } => format!(
            "[server] root is the page with no entries, so {path} answers herald's page linking only what this host already serves to anyone: the discovery document, its feeds and the actors WebFinger finds."
        ),
        Root::Page { entries } => format!(
            "[server] root is the page, so {path} answers herald's page, telling the newest {entries} entries the instance's feeds list and linking only what this host already serves to anyone: the discovery document, its feeds and the actors WebFinger finds; set root = {{ entries = 0 }} for its links alone, \"none\" for a 404 there, or {{ redirect = \"https://…\" }} to send it elsewhere."
        ),
        Root::Nothing => format!(
            "[server] root is \"none\", so {path} answers 404, as a path herald does not serve."
        ),
        Root::Redirect(to) => format!("[server] root sends {path} to {to}."),
    });
}

/// A note, where `[server] base` is set and the instance or an actor is
/// served, that the documents found at the host's root lie under the base,
/// and that the site serving the root forwards them.
pub(super) fn forwarded(config: &Config, notes: &mut Vec<String>) {
    let base = &config.server.base;
    let found = config.federation.domain.is_some()
        || config
            .destinations
            .values()
            .any(|destination| destination.acts());
    if base.is_empty() || !found {
        return;
    }
    notes.push(format!(
        "[server] base is {base}, so the discovery document, WebFinger and NodeInfo are served at {base}/.well-known/herald, {base}/.well-known/webfinger and {base}/.well-known/nodeinfo; other heralds and the fediverse ask the host's own /.well-known/, so have the site serving the host's root forward /.well-known/herald, /.well-known/webfinger and /.well-known/nodeinfo to them, as .docs/federation.md shows."
    ));
}
