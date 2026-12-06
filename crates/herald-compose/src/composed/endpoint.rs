//! The store endpoint a Worker serves the database it keeps records in at,
//! as the composition reaches it or serves it (ADR-0119).

use herald_config::{Config, Uses};
use herald_records::Dialect;

use super::Keeping;
use crate::host::Host;
use crate::hosting::Hosting;
use crate::records::Opener;

/// `opener`, reaching the database a Worker keeps through the Worker's
/// store endpoint where `config`'s store is one and `hosting` reaches it
/// so (ADR-0119).
///
/// # Errors
///
/// Where it reaches the endpoint and `[server] url` is not set.
pub(super) fn fronting<H: Host>(
    opener: Opener<H>,
    config: &Config,
    hosting: Hosting,
) -> Result<Opener<H>, String> {
    match config.store.fronted() {
        Some(fronted) if hosting.fronted() => Ok(opener.fronted(
            config
                .server
                .url
                .as_deref()
                .ok_or_else(|| unaddressed(config.store.kind()))?,
            fronted.token,
        )),
        _ => Ok(opener),
    }
}

/// Why a run on a layer reaching a store a Worker keeps through its store
/// endpoint cannot open the `kind` store (ADR-0119).
fn unaddressed(kind: &str) -> String {
    format!(
        "the {kind} store a Worker keeps is reached at the Worker's store endpoint under [server] url, which is not set; set it to the Worker's address"
    )
}

/// The database a Worker run that `uses` the config serves at its store
/// endpoint, a D1 database or a Durable Object's storage, both speaking
/// SQLite: the one `config`'s `[store]` names, where the Worker keeps it
/// itself, as `keeping` says, and `[store] tokens` holds a token
/// (ADR-0119).
pub(super) async fn served_store<H: Host>(
    host: &H,
    config: &Config,
    keeping: Keeping,
    uses: Uses,
) -> Result<Option<(H::Sql, Dialect)>, String> {
    let (Keeping::Stored(hosting), Some(fronted)) = (keeping, config.store.fronted()) else {
        return Ok(None);
    };
    if uses != Uses::Serves || hosting.fronted() || fronted.tokens.is_empty() {
        return Ok(None);
    }
    Ok(Some((host.sql(fronted.at).await?, Dialect::Sqlite)))
}
