//! The activity a store keeps, through its keeper.

use super::*;

struct OneDay(herald_core::ActivityDay);

impl Activity for OneDay {
    fn activity_day(
        &self,
        _: &str,
    ) -> impl Future<Output = Result<Option<Versioned<herald_core::ActivityDay>>, StoreError>> + Send
    {
        ready(Ok(Some(Versioned {
            value: self.0.clone(),
            version: Version(2),
        })))
    }

    fn put_activity_day(
        &self,
        _: &herald_core::ActivityDay,
        expected: Option<Version>,
    ) -> impl Future<Output = Result<Written, StoreError>> + Send {
        ready(Ok(Written::Written(Version(
            expected.map_or(1, |at| at.0 + 1),
        ))))
    }

    fn activity_days(
        &self,
    ) -> impl Future<Output = Result<Vec<herald_core::ActivityDay>, StoreError>> + Send {
        ready(Ok(vec![self.0.clone()]))
    }

    fn expire_activity(&self, _: &str) -> impl Future<Output = Result<(), StoreError>> + Send {
        ready(Ok(()))
    }
}

#[test]
fn activity_is_answered_by_the_store_that_keeps_it_and_refused_by_one_that_does_not() {
    let day = herald_core::ActivityDay::of(Timestamp::UNIX_EPOCH);
    let one = OneDay(day.clone());
    let kept = Some(&one);
    assert_eq!(
        pollster::block_on(kept.activity_day(&day.day)).map(|kept| kept.map(|kept| kept.value)),
        Ok(Some(day.clone()))
    );
    assert_eq!(
        pollster::block_on(kept.put_activity_day(&day, Some(Version(2)))),
        Ok(Written::Written(Version(3)))
    );
    assert_eq!(
        pollster::block_on(kept.activity_days()),
        Ok(vec![day.clone()])
    );
    assert_eq!(pollster::block_on(kept.expire_activity(&day.day)), Ok(()));
    for unkept in [None, Some(&Unkept)] {
        assert_eq!(
            unsupported(unkept.activity_day(&day.day)),
            naming("activity")
        );
        assert_eq!(
            unsupported(unkept.put_activity_day(&day, None)),
            naming("activity")
        );
        assert_eq!(unsupported(unkept.activity_days()), naming("activity"));
        assert_eq!(
            unsupported(unkept.expire_activity(&day.day)),
            naming("activity")
        );
    }
}
