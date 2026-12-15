use std::fmt::Write as _;

use lunarlight_yaml::{Document, Node};

use super::*;

/// The one document of `text` read within [`options`], none where it holds
/// none, or why it is not read, as [`why`] words it.
fn loaded(text: &str) -> Result<Option<Document>, String> {
    match lunarlight_yaml::read(text, &options()) {
        Ok(document) => Ok(Some(document)),
        Err(error) if error.reason() == Kind::Empty => Ok(None),
        Err(error) => Err(why(error.reason(), &error)),
    }
}

/// Lists `n0` to `n{depth}`, `n0` of `width` values and each next one of
/// `width` aliases of the one before.
fn chain(width: usize, depth: usize) -> String {
    let mut text = format!("n0: &n0 [{}]\n", vec!["x"; width].join(","));
    for level in 1..=depth {
        let aliases = vec![format!("*n{}", level - 1); width].join(",");
        writeln!(text, "n{level}: &n{level} [{aliases}]").unwrap();
    }
    text
}

#[test]
fn an_alias_bomb_is_refused_by_the_values_it_expands_to() {
    assert!(loaded(&chain(10, 2)).is_ok());
    assert!(10_usize.checked_pow(20).is_none());
    assert_eq!(
        loaded(&chain(10, 20)).unwrap_err(),
        "which holds more than 100000 values once its aliases are expanded"
    );
}

/// `inner` within `depth` flow lists.
fn nested(depth: usize, inner: &str) -> String {
    format!("{}{inner}{}", "[".repeat(depth), "]".repeat(depth))
}

#[test]
fn a_document_may_nest_as_deep_as_the_most_depth_and_not_one_level_deeper() {
    assert!(loaded(&nested(MOST_DEPTH, "x")).is_ok());
    assert_eq!(
        loaded(&nested(MOST_DEPTH + 1, "x")).unwrap_err(),
        "which nests deeper than 64 levels once its aliases are expanded"
    );
}

#[test]
fn a_document_is_read_as_github_reads_a_workflow() {
    let document = loaded("on: push\n<<: kept\n").unwrap().unwrap();
    let root = document.root();
    assert_eq!(root.get("on").and_then(Node::as_str), Some("push"));
    assert_eq!(root.get("<<").and_then(Node::as_str), Some("kept"));
    assert!(loaded("").unwrap().is_none());
    assert!(loaded("# a comment alone\n").unwrap().is_none());
    assert!(
        loaded("on: [push\n")
            .unwrap_err()
            .starts_with("which is not YAML (line ")
    );
    assert_eq!(
        loaded("on: push\non: release\n").unwrap_err(),
        "which is not read (line 2: a mapping has a key twice)"
    );
    assert!(
        loaded("on: push\n---\nother: one\n")
            .unwrap_err()
            .starts_with("which is not read (")
    );
}
