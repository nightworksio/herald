//! The `[merge_queues.<name>]` table the wizard writes into herald.toml,
//! in place of the one of that name, every other line kept as it was.

use lunarlight_config::toml::Value;

use crate::edited::{put, read, table, tabled};

/// The table every merge queue sits under.
pub(super) const QUEUES: &str = "merge_queues";

/// A queue's keys, in the order they are written.
pub(super) type Keys = Vec<(&'static str, Value)>;

/// The config `text` with `keys` as the merge queue `name`, its table
/// emptied and refilled in place where it was written already.
pub(super) fn placed(text: &str, name: &str, keys: &Keys) -> Result<String, String> {
    let mut file = read(text)?;
    tabled(&file, &[QUEUES])?;
    let path = [QUEUES, name];
    if matches!(file.get(&path), Some(Value::Table(_))) {
        crate::worded(file.clear(&path))?;
    }
    put(&mut file, &path, &table(keys.iter().cloned()))?;
    Ok(file.text().to_owned())
}

/// `keys` as the table of the merge queue `name`, alone.
pub(super) fn shown(name: &str, keys: &Keys) -> String {
    placed("", name, keys).unwrap_or_default()
}
