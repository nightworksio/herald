//! What herald says in a chat, held to the catalog it is written from.

use lunarlight_catalog::{Catalog, Limits, check};

use super::Phrase;

const FILES: [(&str, &str); 2] = [
    (
        "catalog.toml",
        include_str!("../../../messages/catalog.toml"),
    ),
    ("en.toml", include_str!("../../../messages/en.toml")),
];

fn catalog() -> Catalog {
    Catalog::read(FILES, Limits::new()).unwrap()
}

#[test]
fn the_messages_are_written_from_the_catalog() {
    let written = catalog().code().unwrap();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].file(), "src/messages.rs");
    assert!(
        written[0].text() == include_str!("../../messages.rs"),
        "write them again: cargo run -p herald-core --example messages > messages.rs, then move it to crates/herald-core/src"
    );
}

#[test]
fn nothing_is_wrong_with_the_catalog() {
    let found: Vec<String> = check(&catalog()).iter().map(ToString::to_string).collect();
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn every_phrase_the_config_may_word_is_a_message_of_its_name() {
    let catalog = catalog();
    for phrase in Phrase::ALL {
        assert_eq!(
            catalog.message(phrase.name()).is_some(),
            phrase != Phrase::Date,
            "{}",
            phrase.name()
        );
    }
}
