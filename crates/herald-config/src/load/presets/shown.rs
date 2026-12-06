//! What a config's `[presets]` expand to, as `herald.toml` would write
//! them: one table's expansion, and every table a config names its
//! destinations, sources, routes, views, reports, rules and merge queues
//! with.

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::super::{Loader, Value};
use super::{Part, plain};
use crate::error::Errors;
use crate::files::Files;
use crate::kinds::Kinds;

/// The tables the config `text`, read from the file named `file`, expands
/// its `[presets.<name>]` to, as `herald.toml` would write them, a local
/// preset read through `files`.
///
/// # Errors
///
/// Where the config adopts no preset as `name`, or holds a mistake.
pub fn expansion(
    file: &str,
    text: &str,
    files: &dyn Files,
    name: &str,
) -> Result<toml::Table, Errors> {
    let kinds = Kinds::new();
    let mut loader = Loader::new(file, text, &kinds);
    let (root, syntax) = DeTable::parse_recoverable(text);
    let adopts = matches!(
        root.get_ref().get("presets").map(Spanned::get_ref),
        Some(DeValue::Table(presets)) if presets.contains_key(name)
    );
    let mut adopting = Vec::new();
    let (_, expanded) = loader.expanding((root.into_inner(), &syntax), files, &mut adopting);
    let path = format!("presets.{name}");
    if !adopts {
        loader.error(
            &(0..0),
            &path,
            format!("{file} adopts no preset as [{path}]"),
        );
    }
    if !loader.errors.is_empty() {
        return Err(loader.failed());
    }
    let mut written = toml::Table::new();
    let routes: Vec<toml::Value> = expanded
        .routes
        .into_iter()
        .filter(|(at, _)| *at == path)
        .filter_map(|(_, value)| plain(value))
        .collect();
    if !routes.is_empty() {
        written.insert("routes".to_owned(), toml::Value::Array(routes));
    }
    let named = [
        ("templates", expanded.templates),
        ("views", expanded.views),
        ("reports", expanded.reports),
        ("rules", expanded.rules),
        ("merge_queues", expanded.merge_queues),
    ];
    for (section, parts) in named {
        for (at, part, value) in parts {
            let Some(value) = plain(value).filter(|_| at == path) else {
                continue;
            };
            if let toml::Value::Table(tables) = written
                .entry(section)
                .or_insert_with(|| toml::Value::Table(toml::Table::new()))
            {
                tables.insert(part, value);
            }
        }
    }
    Ok(written)
}

/// The tables a config names its destinations, sources, routes, views,
/// reports, rules, merge queues and store with, each its `[presets]` adopt
/// among them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tables {
    /// Each destination's table, by name.
    pub destinations: toml::Table,
    /// Each source's table, by name.
    pub sources: toml::Table,
    /// Each route's table, each board's living route among them.
    pub routes: Vec<toml::Table>,
    /// Each view's table, by name.
    pub views: toml::Table,
    /// Each report's table, each board's among them, by name.
    pub reports: toml::Table,
    /// Each rule's table, by name.
    pub rules: toml::Table,
    /// Each merge queue's table, by name.
    pub merge_queues: toml::Table,
    /// The `[store]` table.
    pub store: toml::Table,
}

/// The tables the config `text`, read from the file named `file`, names its
/// destinations, sources, routes, views, reports, rules, merge queues and
/// store with, a local preset read through `files`, each board's report and
/// living route among the reports and routes.
///
/// # Errors
///
/// Where the config holds a mistake.
pub fn tables(file: &str, text: &str, files: &dyn Files) -> Result<Tables, Errors> {
    let kinds = Kinds::new();
    let mut loader = Loader::new(file, text, &kinds);
    let (root, syntax) = DeTable::parse_recoverable(text);
    let mut adopting = Vec::new();
    let (mut sections, expanded) =
        loader.expanding((root.into_inner(), &syntax), files, &mut adopting);
    let boards = loader.boards(sections.boards.take(), (expanded.reports, expanded.routes));
    if !loader.errors.is_empty() {
        return Err(loader.failed());
    }
    let table = |value: Option<Value<'_>>| {
        value
            .and_then(plain)
            .and_then(|value| value.try_into::<toml::Table>().ok())
            .unwrap_or_default()
    };
    let routes = sections
        .routes
        .and_then(plain)
        .and_then(|value| value.try_into::<Vec<toml::Value>>().ok())
        .unwrap_or_default()
        .into_iter()
        .chain(
            boards
                .routes
                .into_iter()
                .filter_map(|(_, route)| plain(route)),
        )
        .filter_map(|route| route.try_into::<toml::Table>().ok())
        .collect();
    let section = |value: Option<Value<'_>>, parts: Vec<Part<'_>>| {
        let mut written = table(value);
        for (_, name, part) in parts {
            if let Some(part) = plain(part) {
                written.insert(name, part);
            }
        }
        written
    };
    Ok(Tables {
        destinations: table(sections.destinations),
        sources: table(sections.sources),
        routes,
        views: section(sections.views, expanded.views),
        reports: section(sections.reports, boards.reports),
        rules: section(sections.rules, expanded.rules),
        merge_queues: section(sections.merge_queues, expanded.merge_queues),
        store: table(sections.store),
    })
}
