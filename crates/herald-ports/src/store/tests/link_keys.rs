//! The status page's link key where nothing keeps it (ADR-0099 decision 6).

use super::*;

#[test]
fn the_link_key_kept_nowhere_answers_unsupported_naming_it() {
    let key = herald_core::LinkKey {
        key: "k".to_owned(),
    };
    for unkept in [None, Some(&Unkept)] {
        let named = "status page link key";
        assert_eq!(unsupported(unkept.link_key()), naming(named));
        assert_eq!(unsupported(unkept.put_link_key(&key, None)), naming(named));
    }
}
