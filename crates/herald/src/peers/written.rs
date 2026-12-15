//! `herald.toml` edited in place: a peer's table written or removed, and
//! revoked keys added to `[federation] revoked`, every other line kept as
//! it was.

use lunarlight_config::toml::Value;
use lunarlight_config::{Limits, Toml};

/// The table every peer sits under.
const PEERS: &str = "peers";
/// The table the instance's own settings sit under.
const FEDERATION: &str = "federation";
/// The key naming a peer's address.
const URL: &str = "url";
/// The key naming a peer's pinned keys.
const KEYS: &str = "keys";
/// The key naming the keys never trusted again.
const REVOKED: &str = "revoked";

/// `text` read as a TOML file.
fn read(text: &str) -> Result<Toml, String> {
    Toml::read(text, Limits::default()).map_err(|error| error.to_string())
}

/// Whether `file` holds a value at `path` that is no table.
fn untabled(file: &Toml, path: &[&str]) -> bool {
    file.get(path)
        .is_some_and(|value| !matches!(value, Value::Table(_)))
}

/// Where `path` names a value that is no table, why it is not edited.
fn tabled(file: &Toml, path: &[&str]) -> Result<(), String> {
    if untabled(file, path) {
        return Err(format!(
            "{} is not written as a table; edit it by hand",
            path.join(".")
        ));
    }
    Ok(())
}

/// `value` set at `path` of `file`, with the tables on its way added.
fn put(file: &mut Toml, path: &[&str], value: &Value) -> Result<(), String> {
    file.put(path, value).map_err(|error| error.to_string())
}

/// `keys` as a TOML array.
fn array(keys: &[String]) -> Value {
    Value::List(keys.iter().cloned().map(Value::Text).collect())
}

/// The texts of the array at `path`, where `file` holds one.
fn texts(file: &Toml, path: &[&str]) -> Vec<String> {
    match file.get(path) {
        Some(Value::List(items)) => items
            .into_iter()
            .filter_map(|item| match item {
                Value::Text(text) => Some(text),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `[peers.<name>]` as herald writes it, pinning `keys` at `url`.
pub(crate) fn table(name: &str, url: &str, keys: &[String]) -> String {
    pinned("", name, url, keys).unwrap_or_default()
}

/// `text` with `[peers.<name>]` at `url` pinning `keys`: a new table, or
/// the one already there with its `url` and `keys` replaced and every
/// other setting kept.
///
/// # Errors
///
/// `text` is no TOML, or writes `peers` or the peer as something other than
/// a table.
pub(crate) fn pinned(text: &str, name: &str, url: &str, keys: &[String]) -> Result<String, String> {
    let mut file = read(text)?;
    tabled(&file, &[PEERS])?;
    tabled(&file, &[PEERS, name])?;
    put(&mut file, &[PEERS, name, URL], &Value::Text(url.to_owned()))?;
    put(&mut file, &[PEERS, name, KEYS], &array(keys))?;
    Ok(file.text().to_owned())
}

/// `text` with `keys` taken from `[peers.<name>]`, the table removed where
/// it pins no other, and each added once to `[federation] revoked`.
///
/// # Errors
///
/// `text` is no TOML, writes `federation`, `peers`, the peer or a list as
/// something else, or names no such peer.
pub(crate) fn revoked(text: &str, name: &str, keys: &[String]) -> Result<String, String> {
    let mut file = read(text)?;
    tabled(&file, &[PEERS])?;
    tabled(&file, &[FEDERATION])?;
    let kept: Vec<String> = texts(&file, &[PEERS, name, KEYS])
        .into_iter()
        .filter(|key| !keys.contains(key))
        .collect();
    let peer = [PEERS, name];
    let unnamed = || format!("herald.toml names no peer {name}");
    if untabled(&file, &peer) {
        return Err(unnamed());
    }
    let removed = kept.is_empty();
    if removed {
        file.remove(&peer).map_err(|_| unnamed())?;
    } else {
        put(&mut file, &[PEERS, name, KEYS], &array(&kept))?;
    }
    let mut listed = texts(&file, &[FEDERATION, REVOKED]);
    for key in keys {
        if !listed.contains(key) {
            listed.push(key.clone());
        }
    }
    put(&mut file, &[FEDERATION, REVOKED], &array(&listed))?;
    let text = file.text();
    Ok(if removed && text.ends_with("\n\n") {
        format!("{}\n", text.trim_end_matches('\n'))
    } else {
        text.to_owned()
    })
}

#[cfg(test)]
mod tests;
