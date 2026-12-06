use std::collections::BTreeMap;

use herald_core::{Standings, Stood};
use herald_ports::{Cursors, StoreError, Written};

use super::{Checks, NOON};

/// How sources stood after a round, one refused for good and one cut
/// short.
pub(super) fn standings() -> Standings {
    Standings {
        sources: BTreeMap::from([
            (
                "gate".to_owned(),
                Stood {
                    failed: 2,
                    since: Some(NOON),
                    refused: Some(404),
                    cut: None,
                },
            ),
            (
                "runs".to_owned(),
                Stood {
                    failed: 0,
                    since: None,
                    refused: None,
                    cut: Some(NOON),
                },
            ),
        ]),
    }
}

/// Whether how each source stood is kept as one record, written with
/// compare-and-set and read back as written (ADR-0125).
pub(super) async fn standings_kept<S: Cursors>(
    store: &S,
    checks: &mut Checks,
) -> Result<(), StoreError> {
    checks.ensure(
        store.standings().await?.is_none(),
        "a store no round wrote to named how sources stood",
    );
    let stood = standings();
    let first = checks.written(store.put_standings(&stood, None).await?);
    let read = store.standings().await?;
    checks.ensure(
        read.as_ref().map(|read| (&read.value, read.version)) == Some((&stood, first)),
        "how sources stood was not read back as written, at its version",
    );
    checks.ensure(
        read.as_ref().is_some_and(|read| {
            read.value.of("gate").failed == 2 && read.value.of("runs").cut == Some(NOON)
        }),
        "how sources stood was read back without each source's own standing",
    );
    checks.ensure(
        store.put_standings(&stood, None).await? == Written::Conflict,
        "how sources stood was written as new over a record that exists",
    );
    let healed = Standings::default();
    let second = checks.written(store.put_standings(&healed, Some(first)).await?);
    checks.ensure(
        second != first,
        "how sources stood, rewritten, kept its version",
    );
    checks.ensure(
        store.put_standings(&stood, Some(first)).await? == Written::Conflict,
        "how sources stood was written over a version it did not expect",
    );
    checks.ensure(
        store.standings().await?.map(|read| read.value) == Some(healed),
        "a conflicting write changed how sources stood",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_store_that_keeps_how_each_source_stood_passes_the_checks() {
        let mut checks = Checks(Vec::new());
        pollster::block_on(standings_kept(&crate::FakeStore::default(), &mut checks)).unwrap();
        assert_eq!(checks.0, Vec::<String>::new());
    }
}
