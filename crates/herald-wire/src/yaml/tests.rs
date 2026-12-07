use std::fmt::Write as _;

use super::*;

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

/// The values of `yaml` as loaded, keys included.
fn spread(yaml: &Yaml) -> usize {
    1 + match yaml {
        Yaml::Array(items) => items.iter().map(spread).sum(),
        Yaml::Hash(table) => table
            .iter()
            .map(|(key, value)| spread(key) + spread(value))
            .sum(),
        _ => 0,
    }
}

/// The scan of `text`'s events.
fn scanned(text: &str) -> Scanned {
    let mut scanned = Scanned::default();
    Parser::new_from_str(text).load(&mut scanned, true).unwrap();
    scanned
}

#[test]
fn an_alias_bomb_is_counted_from_its_events_and_refused_before_it_loads() {
    let small = chain(10, 2);
    let loaded = YamlLoader::load_from_str(&small).unwrap();
    assert_eq!(spread(&loaded[0]), 1 + (1 + 11) + (1 + 111) + (1 + 1111));
    assert_eq!(scanned(&small).values, spread(&loaded[0]));
    assert_eq!(refused(&small), None);

    let bomb = chain(10, 20);
    assert!(10_usize.checked_pow(20).is_none());
    let scan = scanned(&bomb);
    assert_eq!(
        scan.refused.as_deref(),
        Some("which holds more than 100000 values once its aliases are expanded")
    );
    assert!(scan.values <= MOST_VALUES + 11_111);
    assert_eq!(scan.open.len(), 2);
    assert_eq!(scan.anchors.len(), 5);
    assert_eq!(refused(&bomb), scan.refused);
}

/// `inner` within `depth` flow lists.
fn nested(depth: usize, inner: &str) -> String {
    format!("{}{inner}{}", "[".repeat(depth), "]".repeat(depth))
}

#[test]
fn a_document_may_nest_as_deep_as_the_most_depth_and_not_one_level_deeper() {
    let deepest = refused(&nested(MOST_DEPTH, "x"));
    assert_eq!(deepest, None);
    assert_eq!(
        refused(&nested(MOST_DEPTH + 1, "x")).as_deref(),
        Some("which nests deeper than 64 levels once its aliases are expanded")
    );
    let aliased = |depth| format!("e: &e []\nd: {}\n", nested(depth, "*e"));
    assert_eq!(refused(&aliased(MOST_DEPTH - 2)), None);
    assert_eq!(
        refused(&aliased(MOST_DEPTH - 1)).as_deref(),
        Some("which nests deeper than 64 levels once its aliases are expanded")
    );
}

#[test]
fn a_document_may_hold_as_many_values_as_the_most_values_and_not_one_more() {
    let aliased = |extra: &str| {
        let anchored = vec!["x"; 368].join(",");
        let aliases = vec!["*a"; 270].join(",");
        format!("[&a [{anchored}],{aliases}{extra}]")
    };
    let most = aliased("");
    assert_eq!(scanned(&most).values, MOST_VALUES);
    assert_eq!(refused(&most), None);
    assert_eq!(
        refused(&aliased(",x")).as_deref(),
        Some("which holds more than 100000 values once its aliases are expanded")
    );
}

#[test]
fn a_document_is_loaded_as_its_first_and_its_keys_are_read_from_its_tables() {
    let document = loaded("on: push\n---\nother: one\n").unwrap().unwrap();
    assert_eq!(get(&document, "on"), Some(&Yaml::String("push".to_owned())));
    assert_eq!(get(&document, "other"), None);
    assert_eq!(get(&Yaml::String("on".to_owned()), "on"), None);
    assert_eq!(loaded("").unwrap(), None);
    assert!(loaded("[").unwrap_err().starts_with("which is not YAML ("));
}
