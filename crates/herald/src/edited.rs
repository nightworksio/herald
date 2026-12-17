//! `herald.toml` edited in place through Lunarlight's `Toml`: a value set
//! or a table added, every other line kept as it was.

use lunarlight_config::toml::Value;
use lunarlight_config::{Limits, Toml};

/// `text` read as a TOML file.
pub(crate) fn read(text: &str) -> Result<Toml, String> {
    crate::worded(Toml::read(text, Limits::default()))
}

/// Whether `file` holds a value at `path` that is no table.
pub(crate) fn untabled(file: &Toml, path: &[&str]) -> bool {
    file.get(path)
        .is_some_and(|value| !matches!(value, Value::Table(_)))
}

/// Where `path` names a value that is no table, why it is not edited.
pub(crate) fn tabled(file: &Toml, path: &[&str]) -> Result<(), String> {
    if untabled(file, path) {
        return Err(format!(
            "{} is not written as a table; edit it by hand",
            path.join(".")
        ));
    }
    Ok(())
}

/// `value` set at `path` of `file`, with the tables on its way added.
pub(crate) fn put(file: &mut Toml, path: &[&str], value: &Value) -> Result<(), String> {
    crate::worded(file.put(path, value))
}

/// `text` as a TOML string.
pub(crate) fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

/// `names` as an array of strings.
pub(crate) fn listed<'n>(names: impl IntoIterator<Item = impl AsRef<str> + 'n>) -> Value {
    Value::List(names.into_iter().map(|name| text(name.as_ref())).collect())
}

/// `keys`, in order, as a table written in braces.
pub(crate) fn inline<'k>(keys: impl IntoIterator<Item = (&'k str, Value)>) -> Value {
    Value::Inline(
        keys.into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// `{ secret = "<name>" }`.
pub(crate) fn secret(name: &str) -> Value {
    inline([("secret", text(name))])
}

/// A table of `keys`, in order, written as a section of its own where a
/// header can open it.
pub(crate) fn table<'k>(keys: impl IntoIterator<Item = (&'k str, Value)>) -> Value {
    Value::Table(
        keys.into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// The value `table` writes at `path`, as text.
pub(crate) fn was(table: Option<&Value>, path: &[&str]) -> Option<String> {
    match at(table, path)? {
        Value::Text(text) => Some(text.clone()),
        Value::Integer(number) => Some(number.to_string()),
        _ => None,
    }
}

/// The value `table` holds at `path`.
pub(crate) fn at<'v>(table: Option<&'v Value>, path: &[&str]) -> Option<&'v Value> {
    path.iter().try_fold(table?, |at, key| match at {
        Value::Table(keys) | Value::Inline(keys) => keys
            .iter()
            .find_map(|(named, value)| (named == key).then_some(value)),
        _ => None,
    })
}

/// The names `table` lists at `path`, none where it lists none.
pub(crate) fn was_listed(table: Option<&Value>, path: &[&str]) -> Vec<String> {
    match at(table, path) {
        Some(Value::List(names)) => names
            .iter()
            .filter_map(|name| match name {
                Value::Text(name) => Some(name.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
