//! What the CLI reaches of the store a layer keeps records in, and whether
//! a Worker serves its store endpoint (ADR-0119).

use herald_config::Config;
use herald_records::STORE;

use super::layer::{Layer, Tier};

/// The commands that read the store from the CLI.
const COMMANDS: &str = "herald queue, herald status, herald rerun --apply and herald peer log";

/// Each note on what the CLI reaches of `config`'s store on `layer`, the
/// actions layer of `layers` being the CLI's, and whether the Worker
/// serves its store endpoint there.
pub(super) fn unreached(config: &Config, layer: &Layer, layers: &[Layer]) -> Vec<String> {
    let mut notes: Vec<String> = apart(config, layer, layers).into_iter().collect();
    notes.extend(fronted(config, layer));
    notes.extend(served(config, layer));
    notes
}

/// A note where `layer` keeps `config`'s records in a store the CLI, the
/// actions layer of `layers`, cannot reach.
fn apart(config: &Config, layer: &Layer, layers: &[Layer]) -> Option<String> {
    let kind = config.store.kind();
    let cli = layers
        .iter()
        .find(|candidate| candidate.tier == Tier::Actions)?;
    (layer.tier != Tier::Actions
        && layer.stores.contains(&kind)
        && !cli.stores.contains(&kind))
    .then(|| {
        format!(
            "On the {} layer records are kept in {kind}, which the CLI cannot reach, so {COMMANDS} read none of them; where [status] serve is true, a [status] token reads the status page's JSON from the {0} layer's endpoint.",
            layer.name
        )
    })
}

/// How the CLI, on `layer`, reaches the store a Worker keeps: at the
/// Worker's store endpoint under `[server] url`, with a token `[store]
/// tokens` holds, where the Worker serves it.
fn fronted(config: &Config, layer: &Layer) -> Option<String> {
    let fronted = config
        .store
        .fronted()
        .filter(|_| layer.tier == Tier::Actions)?;
    let kind = config.store.kind();
    Some(match (&config.server.url, fronted.tokens.is_empty()) {
        (None, _) => format!(
            "The CLI reaches the {kind} store a Worker keeps at the Worker's store endpoint under [server] url, which is not set, so {COMMANDS} read none of its records; set it to the Worker's address."
        ),
        (Some(_), true) => format!(
            "The CLI reaches the {kind} store a Worker keeps at the Worker's store endpoint, which the Worker serves where [store] tokens holds a token; it holds none, so {COMMANDS} read none of its records; add one that herald token store prints."
        ),
        (Some(url), false) => format!(
            "The CLI reaches the {kind} store a Worker keeps at {}{STORE}, presenting the store token in {}.",
            url.trim_end_matches('/'),
            fronted.token
        ),
    })
}

/// Whether the Worker, on `layer`, serves the store it keeps at its store
/// endpoint, and what a token `[store] tokens` holds opens there.
fn served(config: &Config, layer: &Layer) -> Option<String> {
    let kind = config.store.kind();
    let fronted = config
        .store
        .fronted()
        .filter(|_| layer.tier != Tier::Actions && layer.stores.contains(&kind))?;
    Some(if fronted.tokens.is_empty() {
        format!(
            "On the {} layer the Worker serves no store endpoint, as [store] tokens holds no token, so the CLI reaches none of the {kind} store's records.",
            layer.name
        )
    } else {
        format!(
            "On the {} layer the Worker serves the {kind} store at {STORE} to each token [store] tokens holds: whoever holds one runs the statements herald keeps its records with there, so reads and writes every record herald keeps, sealed ones as sealed, and reaches what {COMMANDS} reach.",
            layer.name
        )
    })
}
