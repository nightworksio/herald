//! What `/` under herald's base answers on a layer with an endpoint, as
//! `[server] root` says (ADR-0141).

use herald_config::{Config, Root};

/// A note naming what `/` under the base answers.
pub(super) fn rooted(config: &Config, notes: &mut Vec<String>) {
    let path = format!("{}/", config.server.base);
    notes.push(match &config.server.root {
        Root::Page => format!(
            "[server] root is \"page\", so {path} answers herald's page, naming herald and linking only what this host already serves to anyone: the discovery document, its feeds and the actors WebFinger finds; set root = \"none\" for a 404 there, or root = {{ redirect = \"https://…\" }} to send it elsewhere."
        ),
        Root::Nothing => format!(
            "[server] root is \"none\", so {path} answers 404, as a path herald does not serve."
        ),
        Root::Redirect(to) => format!("[server] root sends {path} to {to}."),
    });
}
