use herald_core::LinkKey;
use herald_ports::{LinkKeys, StoreError, Written};

use super::Checks;

/// The key `key`.
pub(super) fn keyed(key: &str) -> LinkKey {
    LinkKey {
        key: key.to_owned(),
    }
}

/// Whether the key the status page's links are signed under is kept as
/// one record, written with compare-and-set.
pub(super) async fn link_keys<S: LinkKeys>(
    store: &S,
    checks: &mut Checks,
) -> Result<(), StoreError> {
    checks.ensure(
        store.link_key().await?.is_none(),
        "a new store holds a key for the status page's links",
    );
    let first = keyed("first");
    let version = checks.written(store.put_link_key(&first, None).await?);
    let read = store.link_key().await?;
    checks.ensure(
        read.as_ref().map(|read| (&read.value, read.version)) == Some((&first, version)),
        "the status page's link key read back otherwise",
    );
    checks.ensure(
        store.put_link_key(&keyed("raced"), None).await? == Written::Conflict,
        "the status page's link key was written as new over one that exists",
    );
    let replaced = keyed("replaced");
    let next = checks.written(store.put_link_key(&replaced, Some(version)).await?);
    checks.ensure(
        store.put_link_key(&first, Some(version)).await? == Written::Conflict,
        "the status page's link key was written over a stale version",
    );
    let read = store.link_key().await?;
    checks.ensure(
        read.as_ref().map(|read| (&read.value, read.version)) == Some((&replaced, next)),
        "the status page's link key did not read back as last written",
    );
    Ok(())
}
