//! An erased store's answers on the activity record.

use super::*;

#[test]
fn every_answer_of_an_erased_store_on_activity_is_the_store_s_own() {
    let store = Refusing { holding: true };
    let erased = Erased(&store as &dyn DynStore);
    let day = herald_core::ActivityDay::default();
    let refusals = [
        answered(crate::Activity::activity_day(&erased, "2026-11-29")),
        answered(crate::Activity::put_activity_day(&erased, &day, None)),
        answered(crate::Activity::activity_days(&erased)),
        answered(crate::Activity::expire_activity(&erased, "2026-11-29")),
    ];
    let by = [
        "activity_day",
        "put_activity_day",
        "activity_days",
        "expire_activity",
    ];
    assert_eq!(refusals, by.map(|by| Some(refused(by))));
}
