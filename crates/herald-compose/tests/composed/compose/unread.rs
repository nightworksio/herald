//! A herald that cannot be composed says each secret it could not read
//! on a line of its own.

use super::*;

#[test]
fn a_herald_missing_two_secrets_says_each_on_a_line_of_its_own() {
    let text = "version = 1\n[store]\nkind = \"deno-kv\"\n[destinations.chat]\nkind = \"slack\"\ntoken = { secret = \"TOKEN\" }\n[destinations.chat.interactions]\nsigning = { secret = \"SIGNING\" }\n";
    let config = load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &herald_compose::kinds(),
    )
    .unwrap();
    let refused = pollster::block_on(Composed::new(
        Hosting::default(),
        config,
        NODE,
        Uses::Serves,
        "test",
    ))
    .err()
    .map(herald_core::Lines::into_parts)
    .unwrap_or_default();
    let unset = |key: &str, name: &str| {
        format!("{key}: no secret is named {name}; set it where this platform keeps secrets")
    };
    assert_eq!(
        refused,
        [
            unset("destinations.chat.interactions.signing", "SIGNING"),
            unset("destinations.chat.token", "TOKEN"),
        ]
    );
}
