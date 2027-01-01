use herald_core::DestinationName;
use herald_ports::{Announcements, StoreError, Subscriptions};

use super::{Checks, announced, subscription};

/// The letters a long name starts with, each of two bytes: with each byte
/// escaped, two such names make a key longer than the 512 bytes every store
/// takes.
const LETTERS: usize = 60;

/// A long name that is told from another by `last` alone.
pub(super) fn long(last: &str) -> String {
    format!("{}{last}", "ü".repeat(LETTERS))
}

/// Whether subscribers of long names, on a project of one, are held once
/// each and forgotten one at a time.
pub(super) async fn subscribers<S: Subscriptions>(
    store: &S,
    checks: &mut Checks,
) -> Result<(), StoreError> {
    let (slack, project) = (DestinationName::new("slack"), long("p"));
    let one = subscription("slack", &project, &long("a"));
    let other = subscription("slack", &project, &long("b"));
    for subscribed in [&one, &other, &one] {
        store.subscribe(subscribed).await?;
    }
    let mut held = store.subscribers(&slack, &project).await?;
    held.sort();
    checks.ensure(
        held == [one.clone(), other.clone()],
        "the subscribers of long names of a project of one were not held once each",
    );
    store.unsubscribe(&one).await?;
    checks.ensure(
        store.subscribers(&slack, &project).await? == [other],
        "a subscriber of a long name removed was still held, or another went with them",
    );
    Ok(())
}

/// Whether what projects of long names last announced is listed once each,
/// as written last, and forgotten one at a time.
pub(super) async fn latest<S: Announcements>(
    store: &S,
    checks: &mut Checks,
) -> Result<(), StoreError> {
    let (one, other) = (long("a"), long("b"));
    let version = checks.written(store.put_latest(&announced(&one, "1.0.0"), None).await?);
    let kept = announced(&other, "1.0.0");
    checks.written(store.put_latest(&kept, None).await?);
    let moved = announced(&one, "1.1.0");
    checks.written(store.put_latest(&moved, Some(version)).await?);
    let mut every = store.every_latest().await?;
    every.retain(|latest| latest.project == one || latest.project == other);
    every.sort_by(|a, b| a.project.cmp(&b.project));
    checks.ensure(
        every == [moved, kept],
        "what projects of long names last announced was not listed once each, as written last",
    );
    store.forget_latest(&one).await?;
    checks.ensure(
        store.latest(&one).await?.is_none() && store.latest(&other).await?.is_some(),
        "a project of a long name whose latest was forgotten was still kept, or another went with it",
    );
    Ok(())
}
