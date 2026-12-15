//! How each source stood after a round, kept, so a failed poll fails the
//! run only once as many polls of its source in a row failed as `[run]
//! failing_polls` lets (ADR-0125), and whether its last poll stopped at
//! the most pages one poll reads (ADR-0128). A source the run's limit
//! stopped before it was read stands as it did (ADR-0133).

use std::collections::BTreeMap;

use herald_config::Config;
use herald_core::{Standings, Went};
use herald_ports::{Cursors as _, Store, Written};
use lunarlight_clock::Clock;

use crate::announce::{Ports, Stop};
use crate::poll::{Sweep, Swept};

/// `swept`, the sweeps of a poll or a report round, once how each source
/// stands after it is kept: each failed sweep told with how many polls of
/// its source in a row failed, or why that is not known (ADR-0125).
pub async fn stood<S: Store, C: Clock, G>(
    config: &Config,
    ports: &Ports<'_, S, C, G>,
    swept: Vec<Swept>,
) -> Vec<Swept> {
    let mut went: BTreeMap<&str, Went> = BTreeMap::new();
    for one in swept
        .iter()
        .filter(|one| !matches!(one.outcome, Sweep::Stopped(Stop::Limit(_))))
    {
        let source = went.entry(one.source.as_str()).or_default();
        source.failed |= one.outcome.failed();
        source.refused = source.refused.or(one.outcome.refused());
        source.cut |= matches!(one.outcome, Sweep::Polled { cut: true, .. });
    }
    let standings = kept(config, ports, &went).await;
    let most = config.run.failing_polls.get();
    swept
        .into_iter()
        .map(|one| {
            if !one.outcome.failed() {
                return one;
            }
            let polls = standings
                .as_ref()
                .map(|standings| standings.of(one.source.as_str()).failed)
                .map_err(Clone::clone);
            Swept {
                outcome: Sweep::Failed {
                    sweep: Box::new(one.outcome),
                    polls,
                    most,
                },
                ..one
            }
        })
        .collect()
}

/// How each source stands once a round went as `went`, kept in the store,
/// tried again as many times as `[store] attempts` says where another run
/// kept it first; or why it could not be read or kept.
async fn kept<S: Store, C: Clock, G>(
    config: &Config,
    ports: &Ports<'_, S, C, G>,
    went: &BTreeMap<&str, Went>,
) -> Result<Standings, String> {
    let cursors = ports.store.cursors();
    let now = ports.clock.now();
    for _ in 0..config.attempts.get() {
        let read = cursors
            .standings()
            .await
            .map_err(|error| error.to_string())?;
        let version = read.as_ref().map(|read| read.version);
        let before = read.map(|read| read.value).unwrap_or_default();
        let after = before.after(went.iter().map(|(source, went)| (*source, *went)), now);
        if after == before {
            return Ok(after);
        }
        match cursors
            .put_standings(&after, version)
            .await
            .map_err(|error| error.to_string())?
        {
            Written::Written(_) => return Ok(after),
            Written::Conflict => {}
        }
    }
    Err("other runs kept how their sources stood first each time it was written".to_owned())
}
