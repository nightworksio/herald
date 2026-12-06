//! The Worker's own `wrangler.toml`, read beside the config or where
//! `--wrangler` names it (ADR-0116).

use std::path::Path;

use herald_flows::Wrangler;
use toml::{Table, Value};

/// The name of a Worker's file beside the config.
pub(crate) const BESIDE: &str = "wrangler.toml";

/// Where doctor reads the Worker's file: where `named` says, or beside the
/// config at `config`.
pub(crate) fn path(config: &str, named: Option<&str>) -> String {
    named.map_or_else(
        || {
            Path::new(config)
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .join(BESIDE)
                .display()
                .to_string()
        },
        ToOwned::to_owned,
    )
}

/// The Worker's file `text`, read at `path`.
///
/// # Errors
///
/// Why `text` is not a `wrangler.toml` doctor reads.
pub(crate) fn read(path: &str, text: &str) -> Result<Wrangler, String> {
    let table: Table = toml::from_str(text).map_err(|error| {
        format!(
            "{path} is not TOML: {}",
            error.message().trim_end_matches('\n')
        )
    })?;
    let texts = |value: Option<&Value>| -> Vec<String> {
        value
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(ToOwned::to_owned)
            .collect()
    };
    let tables = |value: Option<&Value>| -> Vec<Table> {
        value
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_table)
            .cloned()
            .collect()
    };
    let text_of = |table: &Table, key: &str| {
        table
            .get(key)
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
    };
    Ok(Wrangler {
        path: path.to_owned(),
        crons: texts(
            table
                .get("triggers")
                .and_then(Value::as_table)
                .and_then(|triggers| triggers.get("crons")),
        ),
        vars: table
            .get("vars")
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect(),
        databases: tables(table.get("d1_databases"))
            .iter()
            .filter_map(|database| text_of(database, "binding"))
            .collect(),
        objects: tables(
            table
                .get("durable_objects")
                .and_then(Value::as_table)
                .and_then(|objects| objects.get("bindings")),
        )
        .iter()
        .filter_map(|bound| Some((text_of(bound, "name")?, text_of(bound, "class_name")?)))
        .collect(),
        ai: table
            .get("ai")
            .and_then(Value::as_table)
            .and_then(|ai| text_of(ai, "binding")),
    })
}

#[cfg(test)]
mod tests;
