//! What doctor names of how each source stood after its last poll: each
//! whose last poll stopped at the most pages one poll reads before it
//! reached what the poll before had read (ADR-0128).

use herald_config::Config;
use herald_core::Standings;
use herald_ports::{Cursors, StoreError, Versioned};

use super::{Findings, gap};

/// Each source of `config` whose last poll, as `cursors` keeps how each
/// stood, stopped at the most pages one poll reads before it reached what
/// the poll before had read: a note naming it; or a gap where how each
/// stood cannot be read, unless the store keeps no such record.
pub async fn cut_short<C: Cursors>(config: &Config, cursors: &C) -> Findings {
    noted(config, cursors.standings().await)
}

/// What doctor names of each source of `config`, from how each stood as
/// `read` says.
fn noted(config: &Config, read: Result<Option<Versioned<Standings>>, StoreError>) -> Findings {
    let mut findings = Findings::default();
    let standings = match read {
        Ok(read) => read.map(|read| read.value).unwrap_or_default(),
        Err(StoreError::Unsupported { .. }) => return findings,
        Err(error) => {
            findings.gaps.push(gap(
                "reading how each source stood after its last poll",
                "store".to_owned(),
                error.to_string(),
            ));
            return findings;
        }
    };
    for name in config.sources.keys() {
        if let Some(at) = standings.of(name.as_str()).cut {
            findings.notes.push(format!(
                "sources.{name}: its last poll, at {at}, stopped at the most pages one poll reads before it reached what the poll before had read, so what it left unread is not announced; raise sources.{name}.pages, or poll it more often.",
                name = name.as_str()
            ));
        }
    }
    findings
}
