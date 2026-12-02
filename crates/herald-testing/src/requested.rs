//! Every request a crate's fixtures record, as a kind's declared calls are
//! checked against (ADR-0100 decision 2).

use std::path::Path;

use herald_ports::REDACTED;
use serde_json::Value;

/// One request a fixture records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requested {
    /// The fixture's file, under the directory read.
    pub file: String,
    /// The method.
    pub method: String,
    /// The URL's path, or the redacted URL where the whole URL is a secret.
    pub path: String,
}

/// Every request the JSON fixtures under `dir` record, wherever a
/// `request` holding a `method` and a `url` stands in them.
///
/// # Errors
///
/// Where `dir` or a fixture cannot be read, or a fixture is not JSON.
#[expect(
    clippy::disallowed_methods,
    reason = "a kind's test reads every fixture its crate records"
)]
pub fn requested(dir: &Path) -> Result<Vec<Requested>, String> {
    let mut found = Vec::new();
    let mut files = Vec::new();
    listed(dir, &mut files)?;
    files.sort();
    for file in files {
        let name = file
            .strip_prefix(dir)
            .unwrap_or(&file)
            .display()
            .to_string();
        let text = std::fs::read_to_string(&file).map_err(|error| format!("{name}: {error}"))?;
        let value = serde_json::from_str(&text).map_err(|error| format!("{name}: {error}"))?;
        walked(&value, &name, &mut found);
    }
    Ok(found)
}

/// Every `.json` file under `dir`, into `files`.
#[expect(
    clippy::disallowed_methods,
    reason = "a kind's test reads every fixture its crate records"
)]
fn listed(dir: &Path, files: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    let unread = |error: std::io::Error| format!("{}: {error}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(unread)? {
        let path = entry.map_err(unread)?.path();
        if path.is_dir() {
            listed(&path, files)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            files.push(path);
        }
    }
    Ok(())
}

/// Each request `value` holds, from the fixture `file`, into `found`.
fn walked(value: &Value, file: &str, found: &mut Vec<Requested>) {
    match value {
        Value::Object(fields) => {
            if let Some(request) = fields.get("request")
                && let (Some(method), Some(url)) = (
                    request.get("method").and_then(Value::as_str),
                    request.get("url").and_then(Value::as_str),
                )
            {
                found.push(Requested {
                    file: file.to_owned(),
                    method: method.to_owned(),
                    path: path_of(url),
                });
            }
            for field in fields.values() {
                walked(field, file, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                walked(item, file, found);
            }
        }
        _ => {}
    }
}

/// The path of `url`, its query aside; `url` itself where it is a redacted
/// secret.
fn path_of(url: &str) -> String {
    if url.starts_with(REDACTED) {
        return url.to_owned();
    }
    let after = url.split_once("://").map_or(url, |(_, rest)| rest);
    let path = after.find('/').map_or("/", |start| &after[start..]);
    path.split_once('?')
        .map_or(path, |(path, _)| path)
        .to_owned()
}

#[cfg(test)]
mod tests;
