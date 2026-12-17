//! The workspace itself holds its layering.

use std::path::Path;

use herald_arch::{read, violations};

#[test]
fn every_crate_names_only_the_layers_before_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let workspace = read(&root).unwrap();
    assert!(
        workspace
            .packages
            .iter()
            .any(|package| package.name == "herald-core"),
        "the workspace was not read"
    );
    let found: Vec<String> = violations(&workspace)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}
