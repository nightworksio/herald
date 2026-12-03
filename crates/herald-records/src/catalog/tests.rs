use herald_core::RecordKind;
use herald_ports::Held;

use super::*;

#[test]
fn every_kind_of_record_is_catalogued_once_in_the_order_a_store_lists_them() {
    let held: Vec<Held> = RECORDS.iter().map(|record| record.held).collect();
    assert_eq!(held, Held::ALL);
    for record in RECORDS {
        assert!(!record.records.is_empty(), "{:?}", record.held);
        for fields in record.records {
            assert!(!fields.fields.is_empty(), "{}", fields.name);
        }
    }
}

#[test]
fn a_kind_store_keeps_names_is_kept_only_for_it() {
    let switched: Vec<(Held, RecordKind)> = RECORDS
        .iter()
        .filter_map(|record| record.switch().map(|switch| (record.held, switch)))
        .collect();
    assert_eq!(
        switched,
        [
            (Held::Subscriptions, RecordKind::Subscriptions),
            (Held::Pins, RecordKind::Pins),
            (Held::Notes, RecordKind::Notes),
            (Held::Latest, RecordKind::Latest),
            (Held::Inboxes, RecordKind::Subscriptions),
        ]
    );
}

#[test]
fn every_setting_a_record_is_kept_by_is_in_the_settings_reference() {
    let reference = include_str!("../../../../.docs/settings.md");
    let mut named = 0;
    for record in RECORDS {
        for kept in record.kept {
            for (at, part) in kept.split('`').enumerate() {
                if at % 2 == 1 && part.contains('.') {
                    named += 1;
                    assert!(
                        reference.contains(&format!("| `{part}` |")),
                        "{part} is no setting"
                    );
                }
            }
        }
    }
    assert_eq!(named, 10);
}
