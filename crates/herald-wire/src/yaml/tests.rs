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
    let started = std::time::Instant::now();
    let scan = scanned(&bomb);
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    assert_eq!(
        scan.refused.as_deref(),
        Some("which holds more than 100000 values once its aliases are expanded")
    );
    assert!(scan.values <= MOST_VALUES + 11_111);
    assert_eq!(scan.open.len(), 2);
    assert_eq!(scan.anchors.len(), 5);
    assert_eq!(refused(&bomb), scan.refused);
}
