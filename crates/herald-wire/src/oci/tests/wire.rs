use std::collections::BTreeMap;

use jiff::Timestamp;

use super::super::wire::{annotated, created};

const LIMIT: usize = 1 << 20;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn an_image_config_says_when_it_was_created_unless_at_the_epoch() {
    assert_eq!(
        created(
            LIMIT,
            br#"{"created":"2025-07-15T19:29:15.5Z","os":"linux"}"#
        )
        .unwrap(),
        Some(at("2025-07-15T19:29:15.5Z"))
    );
    assert_eq!(
        created(LIMIT, br#"{"created":"1970-01-01T00:00:00Z"}"#).unwrap(),
        None
    );
    assert_eq!(
        created(LIMIT, br#"{"created":"1970-01-01T00:00:01Z"}"#).unwrap(),
        Some(at("1970-01-01T00:00:01Z"))
    );
    assert_eq!(created(LIMIT, b"{}").unwrap(), None);
    assert!(created(LIMIT, b"[]").is_err());
}

#[test]
fn an_annotation_says_when_an_image_was_created_unless_at_the_epoch_or_no_time() {
    let said = |at: &str| {
        annotated(&BTreeMap::from([(
            "org.opencontainers.image.created".to_owned(),
            at.to_owned(),
        )]))
    };
    assert_eq!(
        said("2025-07-15T19:29:15Z"),
        Some(at("2025-07-15T19:29:15Z"))
    );
    assert_eq!(said("1970-01-01T00:00:00Z"), None);
    assert_eq!(said("yesterday"), None);
    assert_eq!(annotated(&BTreeMap::new()), None);
}
