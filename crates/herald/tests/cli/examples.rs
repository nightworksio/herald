//! Every config the repository documents or ships holds to the published
//! schema, and the schema refuses what the loader refuses (ADR-0006).

use std::path::{Path, PathBuf};

use herald_config::schema;
use lunarlight_schema::Schema;
use serde_json::{Value, json};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

fn published() -> Value {
    serde_json::from_str(&schema(&herald_compose::kinds())).unwrap()
}

/// The schema with nothing required at the top, for a part of a config.
fn partial() -> Value {
    let mut schema = published();
    schema.as_object_mut().unwrap().remove("required");
    schema
}

fn json(text: &str) -> Value {
    serde_json::to_value(toml::from_str::<toml::Table>(text).unwrap()).unwrap()
}

/// `schema` as `lunarlight-schema` holds a value to it.
fn held(schema: &Value) -> Schema {
    Schema::read(&schema.to_string()).unwrap()
}

/// The first place the config `text` is off `schema`, with what is there.
fn mistake(schema: &Schema, text: &str) -> Option<String> {
    let value = json(text).to_string();
    schema
        .check(&value)
        .unwrap()
        .map(|failure| format!("{failure}: {}", &value[failure.span()]))
}

/// Each fenced TOML block of `markdown`, its indent taken off.
fn blocks(markdown: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<(usize, String)> = None;
    for line in markdown.lines() {
        let indent = line.len() - line.trim_start().len();
        match (&mut open, line.trim_start()) {
            (None, "```toml") => open = Some((indent, String::new())),
            (Some(_), "```") => blocks.extend(open.take().map(|(_, block)| block)),
            (Some((indent, block)), _) => {
                block.push_str(line.get(*indent..).unwrap_or_default());
                block.push('\n');
            }
            (None, _) => {}
        }
    }
    blocks
}

/// The config the Helm chart's values give, its indent taken off.
fn charted(values: &str) -> String {
    values
        .lines()
        .skip_while(|line| *line != "config: |")
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with("  "))
        .fold(String::new(), |mut config, line| {
            config.push_str(line.get(2..).unwrap_or_default());
            config.push('\n');
            config
        })
}

fn shipped() -> Vec<PathBuf> {
    let mut found = vec![PathBuf::from("herald.toml")];
    let mut pending = vec![
        PathBuf::from("deploy"),
        PathBuf::from(".github/dogfood"),
        PathBuf::from(".github/herald"),
    ];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(root().join(&directory)).unwrap() {
            let entry = entry.unwrap();
            let path = directory.join(entry.file_name());
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().unwrap().is_dir() {
                if name != "node_modules" {
                    pending.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|extension| extension == "toml")
                && format!("\n{}", read(&path)).contains("\nversion = 1\n")
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_shipped_config_holds_to_the_schema() {
    let schema = held(&published());
    let shipped = shipped();
    assert!(shipped.len() >= 10, "{shipped:?}");
    for path in shipped {
        let text = format!("\n{}", read(&path));
        assert_eq!(mistake(&schema, &text), None, "{path:?}");
    }
    let chart = charted(&read(Path::new("deploy/helm/herald/values.yaml")));
    assert!(chart.contains("[store]"), "{chart}");
    assert_eq!(mistake(&schema, &chart), None);
}

#[test]
fn every_toml_block_of_the_guides_holds_to_the_schema() {
    let schema = held(&partial());
    for (guide, least) in [
        ("README.md", 6),
        (".docs/federation.md", 3),
        (".docs/runs.md", 1),
        (".docs/registries.md", 4),
        (".docs/alerts.md", 1),
        (".docs/pulls.md", 1),
        (".docs/issues.md", 1),
        (".docs/queue.md", 3),
        (".docs/deciders.md", 1),
    ] {
        let blocks = blocks(&read(Path::new(guide)));
        assert!(blocks.len() >= least, "{guide}: {blocks:?}");
        for block in blocks {
            assert_eq!(mistake(&schema, &block), None, "{guide}: {block}");
        }
    }
}

#[test]
fn a_fenced_block_is_read_whatever_its_indent() {
    assert_eq!(
        blocks("text\n  ```toml\n  a = 1\n\n  b = 2\n  ```\n```toml\nc = 3\n```\n```sh\nd\n```\n"),
        ["a = 1\n\nb = 2\n", "c = 3\n"]
    );
    assert_eq!(
        charted("image: x\nconfig: |\n  version = 1\n\n  [store]\nserver:\n  jobs: 1\n"),
        "version = 1\n\n[store]\n"
    );
}

#[test]
fn the_schema_refuses_what_the_loader_refuses() {
    let schema = held(&partial());
    let refused = [
        "version = 2",
        "[server]\nsilence = \"+5m\"",
        "[server]\nsilence = \"0s\"",
        "[server]\nbody = \"0MiB\"",
        "[templates.t]\ntitle = \"t\"\nbody = \"b\"\nfile = \"f\"",
        "[templates.t]\ntitle = \"t\"",
        "[apps.ci]\nprojects = [\"herald\"]\ntokens = [\"sha256:…\"]",
        "[apps.ci]\nprojects = []",
        "[apps.ci]\ntokens = []",
        "[server]\nlisten = \"127.0.0.1:8080\"\nunknown = 1",
        "[render]\nfuel = 400001",
        "[server.inbound]\ncovered = 3",
    ];
    for text in refused {
        assert!(mistake(&schema, text).is_some(), "{text}");
    }
    let taken = [
        "version = 1",
        "[server]\nsilence = \"30s\"\naccept_pause = \"250ms\"",
        "[templates.t]\ntitle = \"t\"\nfile = \"t.md.j2\"",
        "[apps.ci]\nprojects = [\"herald\"]",
        "[apps.ci]\npeers = [\"plugin-ci\"]",
    ];
    for text in taken {
        assert_eq!(mistake(&schema, text), None, "{text}");
    }
}

#[test]
fn the_schema_names_each_definition_once_and_allows_no_null() {
    let schema = published();
    let names: Vec<&String> = schema["$defs"].as_object().unwrap().keys().collect();
    assert!(
        names
            .iter()
            .all(|name| !name.ends_with(|last: char| last.is_ascii_digit())),
        "{names:?}"
    );
    assert!(!schema.to_string().contains("null"));
    assert_eq!(
        schema["$defs"]["Version"],
        json!({ "type": "integer", "const": 1 })
    );
}
