use std::collections::BTreeSet;

use super::WRITABLE;

#[test]
fn every_key_of_a_table_a_local_preset_holds_is_allowed_or_refused_with_why_once() {
    for section in ["routes", "templates", "views", "reports", "rules"] {
        let written = crate::presets::taken(section);
        let writable = WRITABLE
            .iter()
            .find(|writable| writable.section == section)
            .unwrap();
        let mut stated: Vec<&str> = writable.allowed.to_vec();
        stated.extend(writable.refused.iter().flat_map(|(keys, _)| keys.iter()));
        let once: BTreeSet<&str> = stated.iter().copied().collect();
        assert_eq!(once.len(), stated.len(), "{section}: a key is stated twice");
        let unstated: Vec<&String> = written
            .iter()
            .filter(|key| !once.contains(key.as_str()))
            .collect();
        assert!(
            unstated.is_empty(),
            "{section}: allow or refuse {unstated:?} for a local preset, saying why"
        );
        let unknown: Vec<&&str> = once
            .iter()
            .filter(|key| !written.contains(**key) && !["act", "viewers"].contains(*key))
            .collect();
        assert!(unknown.is_empty(), "{section}: no such key {unknown:?}");
    }
}
