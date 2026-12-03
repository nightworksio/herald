use herald_core::{ActivityDay, Happened, Happening, OfRepository, RunKind, Unadmitted};
use herald_ports::{Activity, StoreError, Version, Written};

use super::Checks;

/// A day holding two entries of an event from `source`, one naming the
/// repository it is of and one kept as an entry was before entries named
/// it, and a refused request to it.
fn day_of(day: &str, source: &str) -> ActivityDay {
    let entry = |origin: Option<OfRepository>| Happened {
        at: super::NOON,
        run: RunKind::Server,
        did: Happening::Event {
            source: source.to_owned(),
            identity: "github.com/1/v1".to_owned(),
            kind: "release".to_owned(),
            project: "widget".to_owned(),
            visibility: None,
            origin,
            routes: Vec::new(),
        },
    };
    let named = OfRepository {
        host: "github.com".to_owned(),
        repository: "acme/widget".to_owned(),
    };
    let mut kept = ActivityDay {
        day: day.to_owned(),
        entries: vec![entry(None), entry(Some(named))],
        ..ActivityDay::default()
    };
    kept.refusing((source, Unadmitted::Unverified), 1, super::NOON);
    kept
}

/// Whether what herald did is kept one record per day, written with
/// compare-and-set, listed and forgotten before a day.
pub(super) async fn days<S: Activity>(store: &S, checks: &mut Checks) -> Result<(), StoreError> {
    checks.ensure(
        store.activity_day("2027-01-02").await?.is_none()
            && store.activity_days().await?.is_empty(),
        "a new store keeps a day of activity",
    );
    let first = day_of("2027-01-02", "forge");
    let at = checks.written(store.put_activity_day(&first, None).await?);
    checks.ensure(
        store.put_activity_day(&first, None).await? == Written::Conflict
            && store.put_activity_day(&first, Some(Version(0))).await? == Written::Conflict,
        "a day of activity was written over a version it did not expect",
    );
    let mut next = first.clone();
    next.more = 1;
    checks.written(store.put_activity_day(&next, Some(at)).await?);
    let earlier = day_of("2027-01-01", "slack");
    checks.written(store.put_activity_day(&earlier, None).await?);
    checks.ensure(
        store
            .activity_day("2027-01-02")
            .await?
            .is_some_and(|kept| kept.value == next),
        "a day of activity read back was not the one written last",
    );
    let mut listed = store.activity_days().await?;
    listed.sort_by(|one, other| one.day.cmp(&other.day));
    checks.ensure(
        listed == vec![earlier, next.clone()],
        "the days of activity were not listed as written",
    );
    store.expire_activity("2027-01-02").await?;
    checks.ensure(
        store.activity_days().await? == vec![next],
        "a day of activity before the day expired was kept, or one from it forgotten",
    );
    Ok(())
}
