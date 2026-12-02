//! What a config needs at each platform: each permission its destinations
//! and sources use, and the routes that need it, and each host they call
//! (ADR-0100).

use herald_kinds::{Declared, Permit};

use crate::kinds::Kinds;
use crate::load::Tables;

/// Whether a table is a destination's or a source's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A destination.
    Destination,
    /// A source.
    Source,
}

/// A permission a config needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    /// The permission.
    pub permit: Permit,
    /// The id of each route that needs it; none where the table alone does.
    pub routes: Vec<String>,
}

/// What one destination or source of a config needs at its platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Needs {
    /// Whether it is a destination or a source.
    pub role: Role,
    /// Its name, as its table is named.
    pub name: String,
    /// Its kind.
    pub kind: &'static str,
    /// Each permission it needs, in the order its kind declares them.
    pub needs: Vec<Need>,
    /// Each host it calls, each `{key=default}` written as its table sets
    /// the key, else as its default.
    pub hosts: Vec<String>,
}

/// What each destination and then each source of the config `tables`
/// needs at its platform, read through the kinds `kinds` declares; a table
/// of a kind none declares names nothing.
#[must_use]
pub fn needs(tables: &Tables, kinds: &Kinds) -> Vec<Needs> {
    let destinations = tables.destinations.iter().filter_map(|(name, table)| {
        let routes = tables
            .routes
            .iter()
            .filter(|route| route.get("destination").and_then(toml::Value::as_str) == Some(name));
        needed(
            Role::Destination,
            name,
            table,
            routes,
            &kinds.destinations_declared(),
        )
    });
    let sources = tables.sources.iter().filter_map(|(name, table)| {
        let routes = tables.routes.iter().filter(|route| {
            route
                .get("sources")
                .and_then(toml::Value::as_array)
                .is_some_and(|sources| sources.iter().any(|source| source.as_str() == Some(name)))
        });
        needed(Role::Source, name, table, routes, &kinds.sources_declared())
    });
    destinations.chain(sources).collect()
}

/// What the table `table` named `name` needs, routed by `routes`, where a
/// kind of `declared` is its kind.
fn needed<'a>(
    role: Role,
    name: &str,
    table: &toml::Value,
    routes: impl Iterator<Item = &'a toml::Table>,
    declared: &[Declared],
) -> Option<Needs> {
    let table = table.as_table()?;
    let kind = table.get("kind").and_then(toml::Value::as_str)?;
    let declared = declared.iter().find(|declared| declared.kind == kind)?;
    let alone = |key: &str| read(table, key);
    let routes: Vec<(String, &toml::Table)> = routes
        .map(|route| (read(route, "id").unwrap_or_default(), route))
        .collect();
    let needs = declared
        .permits
        .iter()
        .filter_map(|permit| {
            if permit.when.holds(&alone) {
                return Some(Need {
                    permit: *permit,
                    routes: Vec::new(),
                });
            }
            let routed: Vec<String> = routes
                .iter()
                .filter(|(_, route)| {
                    permit
                        .when
                        .holds(&|key: &str| read(route, key).or_else(|| read(table, key)))
                })
                .map(|(id, _)| id.clone())
                .collect();
            (!routed.is_empty()).then_some(Need {
                permit: *permit,
                routes: routed,
            })
        })
        .collect();
    let hosts = declared
        .hosts
        .iter()
        .filter(|host| {
            host.when.holds(&alone)
                || routes.iter().any(|(_, route)| {
                    host.when
                        .holds(&|key: &str| read(route, key).or_else(|| read(table, key)))
                })
        })
        .map(|host| written(host.origin, table))
        .collect();
    Some(Needs {
        role,
        name: name.to_owned(),
        kind,
        needs,
        hosts,
    })
}

/// The value the dotted `key` has in `table`: a string as it is written,
/// a table or a list as `true`, anything else as TOML writes it; `None`
/// where it is not set.
fn read(table: &toml::Table, key: &str) -> Option<String> {
    let mut parts = key.split('.');
    let mut value = table.get(parts.next()?)?;
    for part in parts {
        value = value.as_table()?.get(part)?;
    }
    Some(match value {
        toml::Value::String(text) => text.clone(),
        toml::Value::Table(_) | toml::Value::Array(_) => "true".to_owned(),
        other => other.to_string(),
    })
}

/// `origin` with each `{key}` or `{key=default}` written as `table` sets
/// the key, else as its default; a `{key}` with neither stays as it is.
fn written(origin: &str, table: &toml::Table) -> String {
    let mut out = String::new();
    let mut rest = origin;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some((key, tail)) = after.split_once('}') else {
            out.push('{');
            rest = after;
            continue;
        };
        let (key, default) = key.split_once('=').unwrap_or((key, ""));
        match read(table, key) {
            Some(value) => out.push_str(&value),
            None if !default.is_empty() => out.push_str(default),
            None => {
                out.push('{');
                out.push_str(key);
                out.push('}');
            }
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;
