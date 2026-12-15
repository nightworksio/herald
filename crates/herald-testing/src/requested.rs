//! Every request a crate's fixtures record, as a kind's declared calls are
//! checked against (ADR-0100 decision 2).

use std::path::Path;

use lunarlight_secret::REDACTED_PREFIX;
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

/// Each of `called`, a method and a path, that `declared` does not name,
/// written `METHOD path`.
#[must_use]
pub fn undeclared(called: &[(&str, String)], declared: impl Fn(&str, &str) -> bool) -> Vec<String> {
    called
        .iter()
        .filter(|(method, path)| !declared(method, path))
        .map(|(method, path)| format!("{method} {path}"))
        .collect()
}

/// Where a file's inline test module starts.
const INLINE_TESTS: &str = "#[cfg(test)]\nmod tests {";

/// Each of `paths` with a literal segment that no file of the code under
/// any of `srcs` writes, test files (`tests.rs` and `tests/`), inline test
/// modules and the lines declaring a call (`call(Method::…` or `path: "…`)
/// left out; a
/// `{}` or `*` segment, or a path that is a secret's redacted form, names
/// no literal.
///
/// # Errors
///
/// The file or directory that could not be read.
#[expect(
    clippy::disallowed_methods,
    reason = "a kind's test reads the code its calls are written in"
)]
pub fn unwritten<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    srcs: &[&Path],
) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for src in srcs {
        sources(src, &mut files)?;
    }
    let mut code = String::new();
    for file in files {
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        for line in text.split(INLINE_TESTS).next().unwrap_or_default().lines() {
            if !declaring(line) {
                code.push_str(line);
                code.push('\n');
            }
        }
    }
    Ok(paths
        .into_iter()
        .filter(|path| {
            !path.starts_with(REDACTED_PREFIX)
                && path
                    .split('/')
                    .any(|segment| !matches!(segment, "" | "{}" | "*") && !code.contains(segment))
        })
        .map(str::to_owned)
        .collect())
}

/// Whether `line` declares a call rather than makes one.
fn declaring(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("call(Method::") || line.starts_with("path: \"")
}

#[expect(
    clippy::disallowed_methods,
    reason = "a kind's test reads the code its calls are written in"
)]
fn sources(dir: &Path, files: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    let unread = |error: std::io::Error| format!("{}: {error}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(unread)? {
        let path = entry.map_err(unread)?.path();
        let tests = path.file_stem().is_some_and(|stem| stem == "tests");
        if tests {
            continue;
        }
        if path.is_dir() {
            sources(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

/// The path of `url`, its query left out; `url` itself where it is a
/// secret's redacted form.
#[must_use]
pub fn path_of(url: &str) -> String {
    if url.starts_with(REDACTED_PREFIX) {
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
