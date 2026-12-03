use super::*;
use herald_ports::Store;

#[test]
fn the_store_answers_every_kind_itself() {
    let store = FakeStore::default();
    let itself = |answered: Option<&FakeStore>| {
        answered.is_some_and(|kept| std::ptr::eq(kept, &raw const store))
    };
    assert!(itself(store.ledger()));
    assert!(itself(store.cursors()));
    assert!(itself(store.schedules()));
    assert!(itself(store.subscriptions()));
    assert!(itself(store.pins()));
    assert!(itself(store.deliveries()));
    assert!(itself(store.notes()));
    assert!(itself(store.announcements()));
    assert!(itself(store.inboxes()));
    assert!(itself(store.positions()));
    assert!(itself(store.decisions()));
    assert!(itself(store.pulls()));
    assert!(itself(store.recalls()));
    assert!(itself(store.actions()));
    assert!(itself(store.activity()));
    assert!(itself(store.link_keys()));
    assert!(itself(store.waiting()));
}
