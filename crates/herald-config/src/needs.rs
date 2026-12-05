//! What a config needs at each platform: each permission its destinations,
//! sources and store use, the routes, views, rules and merge queues that
//! need it, and each host they call (ADR-0100).

use std::fmt;

use herald_core::Address;
use herald_kinds::{Decision, Declared, GITHUB_TOKEN, Job, Permit, Setting};

use crate::kinds::Kinds;
use crate::load::Tables;
use crate::views::BUILT_IN_VIEW;

/// Whether a table is a destination's, a source's or the store's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A destination.
    Destination,
    /// A source.
    Source,
    /// The store.
    Store,
}

/// The name the store's needs go by, as its table is named.
const STORE: &str = "store";

/// A table of the config that has a destination or source need a
/// permission beyond its own table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum By {
    /// A route to it, by its id.
    Route(String),
    /// A view naming it that a report or a rule watches, by its name.
    View(String),
    /// A rule watching a view naming it, by its name.
    Rule(String),
    /// A merge queue merging in it, by its name.
    MergeQueue(String),
}

/// A permission a config needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    /// The permission.
    pub permit: Permit,
    /// Each table that has it needed; none where the destination's or
    /// source's own table does.
    pub by: Vec<By>,
    /// What it depends on, which no config decides; none where the config
    /// decides it.
    pub depends: Vec<&'static str>,
    /// Whether a GitHub Actions job's own token makes its requests: the
    /// job itself, or a credential naming the secret `GITHUB_TOKEN`.
    pub job: bool,
}

/// What one destination, source or the store of a config needs at its
/// platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Needs {
    /// Whether it is a destination, a source or the store.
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
    /// Each key of its table naming a secret, as a dotted path.
    pub credentials: Vec<String>,
}

/// A table that reaches a destination or source, how a condition reads its
/// keys there, and the reach it sits within, as a rule within the view it
/// watches.
struct Reach<'a> {
    by: By,
    read: Reader<'a>,
    within: Option<By>,
}

/// How a condition reads a dotted key's setting.
type Reader<'a> = Box<dyn Fn(&str) -> Option<Setting> + 'a>;

/// What each destination, then each source and then the store of the
/// config `tables` needs at its platform, read through the kinds `kinds`
/// declares; a table of a kind none declares names nothing.
#[must_use]
pub fn needs(tables: &Tables, kinds: &Kinds) -> Vec<Needs> {
    let destinations = kinds.destinations_declared();
    let sources = kinds.sources_declared();
    let mut all = Vec::new();
    for (name, table) in &tables.destinations {
        let Some(table) = table.as_table() else {
            continue;
        };
        let reaches = routed(tables, table, &|route| {
            text_of(route, "destination").as_deref() == Some(name)
        });
        all.extend(needed(
            Role::Destination,
            name,
            table,
            &reaches,
            &destinations,
        ));
    }
    for (name, table) in &tables.sources {
        let Some(table) = table.as_table() else {
            continue;
        };
        let mut reaches = routed(tables, table, &|route| names(route, "sources", name));
        reaches.extend(watched(tables, name, table));
        reaches.extend(merged(tables, name, table));
        all.extend(needed(Role::Source, name, table, &reaches, &sources));
    }
    all.extend(needed(
        Role::Store,
        STORE,
        &tables.store,
        &[],
        &kinds.stores_declared(),
    ));
    all
}

/// Each route of `tables` that `routes` picks, reading its keys and else
/// those of `table`.
fn routed<'a>(
    tables: &'a Tables,
    table: &'a toml::Table,
    routes: &dyn Fn(&toml::Table) -> bool,
) -> Vec<Reach<'a>> {
    tables
        .routes
        .iter()
        .filter(|route| routes(route))
        .map(|route| Reach {
            by: By::Route(text_of(route, "id").unwrap_or_default()),
            read: Box::new(move |key: &str| read(route, key).or_else(|| read(table, key))),
            within: None,
        })
        .collect()
}

/// Each view of `tables` naming the source `name` that a report or a rule
/// watches, reading `view.<key>` from the view, and each such rule,
/// reading `rule.<key>` from the rule as well; each other key is read from
/// the source's `table`.
fn watched<'a>(tables: &'a Tables, name: &str, table: &'a toml::Table) -> Vec<Reach<'a>> {
    let built_in = toml::Table::new();
    let viewing = |view: &str| -> Option<toml::Table> {
        match tables.views.get(view) {
            Some(written) => written
                .as_table()
                .filter(|written| names(written, "sources", name))
                .cloned(),
            None => (view == BUILT_IN_VIEW).then(|| built_in.clone()),
        }
    };
    let watching = |watcher: &toml::Value| {
        watcher
            .as_table()
            .and_then(|watcher| text_of(watcher, "view"))
            .unwrap_or_else(|| BUILT_IN_VIEW.to_owned())
    };
    let mut reaches = Vec::new();
    let mut seen = Vec::new();
    for watcher in tables.reports.values().chain(tables.rules.values()) {
        let view = watching(watcher);
        if seen.contains(&view) {
            continue;
        }
        if let Some(read_view) = viewing(&view) {
            reaches.push(Reach {
                by: By::View(view.clone()),
                read: Box::new(move |key: &str| match key.strip_prefix("view.") {
                    Some(key) => read(&read_view, key),
                    None if key == "view" => Some(Setting::Table),
                    None => read(table, key),
                }),
                within: None,
            });
        }
        seen.push(view);
    }
    for (rule, watcher) in &tables.rules {
        let view = watching(watcher);
        let (Some(read_view), Some(read_rule)) = (viewing(&view), watcher.as_table()) else {
            continue;
        };
        reaches.push(Reach {
            by: By::Rule(rule.clone()),
            read: Box::new(move |key: &str| {
                if let Some(key) = key.strip_prefix("rule.") {
                    read(read_rule, key)
                } else if let Some(key) = key.strip_prefix("view.") {
                    read(&read_view, key)
                } else if key == "rule" || key == "view" {
                    Some(Setting::Table)
                } else {
                    read(table, key)
                }
            }),
            within: Some(By::View(view)),
        });
    }
    reaches
}

/// Each merge queue of `tables` merging in the source `name`, reading
/// `merge_queue.<key>` from the queue and each other key from the
/// source's `table`.
fn merged<'a>(tables: &'a Tables, name: &str, table: &'a toml::Table) -> Vec<Reach<'a>> {
    tables
        .merge_queues
        .iter()
        .filter_map(|(queue, written)| {
            let written = written.as_table()?;
            (text_of(written, "source").as_deref() == Some(name)).then(|| Reach {
                by: By::MergeQueue(queue.clone()),
                read: Box::new(move |key: &str| match key.strip_prefix("merge_queue.") {
                    Some(key) => read(written, key),
                    None if key == "merge_queue" => Some(Setting::Table),
                    None => read(table, key),
                }),
                within: None,
            })
        })
        .collect()
}

/// Whether the list `key` of `table` holds `name`.
fn names(table: &toml::Table, key: &str, name: &str) -> bool {
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .is_some_and(|listed| listed.iter().any(|listed| listed.as_str() == Some(name)))
}

/// What the table `table` named `name` needs, reached by `reaches`, where
/// a kind of `declared` is its kind.
fn needed(
    role: Role,
    name: &str,
    table: &toml::Table,
    reaches: &[Reach<'_>],
    declared: &[Declared],
) -> Option<Needs> {
    let kind = table.get("kind").and_then(toml::Value::as_str)?;
    let declared = declared.iter().find(|declared| declared.kind == kind)?;
    let needs = declared
        .permits
        .iter()
        .filter_map(|permit| need(*permit, table, reaches))
        .map(|need| Need {
            job: by_job(&need, table, reaches),
            ..need
        })
        .collect();
    let hosts = declared
        .hosts
        .iter()
        .filter(|host| {
            host.when.holds(&|key: &str| read(table, key))
                || reaches.iter().any(|reach| host.when.holds(&reach.read))
        })
        .map(|host| written(host.origin, table))
        .collect();
    Some(Needs {
        role,
        name: name.to_owned(),
        kind: declared.kind,
        needs,
        hosts,
        credentials: credentials(table, ""),
    })
}

/// Whether a GitHub Actions job's own token makes the requests of `need`
/// of `table`, reached by `reaches`: the job itself, the source's `token`
/// where it reads as no App, or the `write` of the source or of each merge
/// queue needing it, where that credential names the secret `GITHUB_TOKEN`.
fn by_job(need: &Need, table: &toml::Table, reaches: &[Reach<'_>]) -> bool {
    let held = |setting: Option<Setting>| setting == Some(Setting::Text(GITHUB_TOKEN.to_owned()));
    match need.permit.job {
        Job::Apart => false,
        Job::Itself(_) => true,
        Job::Token(_) => read(table, "app").is_none() && held(read(table, "token.secret")),
        Job::Write(_) if need.by.is_empty() => held(read(table, "write.token.secret")),
        Job::Write(_) => reaches
            .iter()
            .filter(|reach| need.by.contains(&reach.by))
            .any(|reach| held((reach.read)("merge_queue.write.token.secret"))),
    }
}

/// Each key under `table`, written after `prefix`, whose value names a
/// secret as `{ secret = "NAME" }`.
fn credentials(table: &toml::Table, prefix: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (key, value) in table {
        let Some(inner) = value.as_table() else {
            continue;
        };
        let path = format!("{prefix}{key}");
        if inner.get("secret").is_some_and(toml::Value::is_str) {
            found.push(path);
        } else {
            found.extend(credentials(inner, &format!("{path}.")));
        }
    }
    found
}

/// Whether `table`, reached by `reaches`, needs `permit`: needed by the
/// table alone or by each reach that decides it is, else by each reach
/// whose need depends on what no config decides; a reach within another
/// that decides the same is left to that one.
fn need(permit: Permit, table: &toml::Table, reaches: &[Reach<'_>]) -> Option<Need> {
    let alone = permit.when.decide(&|key: &str| read(table, key));
    if alone == Decision::Yes {
        return Some(Need {
            permit,
            by: Vec::new(),
            depends: Vec::new(),
            job: false,
        });
    }
    let decided: Vec<(&By, Decision)> = reaches
        .iter()
        .map(|reach| (&reach.by, permit.when.decide(&reach.read)))
        .collect();
    let decision_of = |by: &By| {
        decided
            .iter()
            .find(|(reached, _)| *reached == by)
            .map(|(_, decision)| decision.clone())
    };
    let decided: Vec<(&By, Decision)> = reaches
        .iter()
        .zip(decided.iter())
        .filter(|(reach, (_, decision))| {
            reach
                .within
                .as_ref()
                .is_none_or(|within| decision_of(within).as_ref() != Some(decision))
        })
        .map(|(_, (by, decision))| (*by, decision.clone()))
        .collect();
    let sure: Vec<By> = decided
        .iter()
        .filter(|(_, decision)| *decision == Decision::Yes)
        .map(|(by, _)| (*by).clone())
        .collect();
    if !sure.is_empty() {
        return Some(Need {
            permit,
            by: sure,
            depends: Vec::new(),
            job: false,
        });
    }
    let mut by = Vec::new();
    let mut depends = Vec::new();
    for (reached, decision) in std::iter::once((None, alone)).chain(
        decided
            .into_iter()
            .map(|(by, decision)| (Some(by), decision)),
    ) {
        if let Decision::Depends(on) = decision {
            by.extend(reached.cloned());
            for what in on {
                if !depends.contains(&what) {
                    depends.push(what);
                }
            }
        }
    }
    (!depends.is_empty()).then_some(Need {
        permit,
        by,
        depends,
        job: false,
    })
}

/// How `table` sets the dotted `key`, a `*` part standing for each key of
/// a table: each value it reaches gathered into one list, a string as an
/// item, a list's items as items; `None` where it sets none.
fn read(table: &toml::Table, key: &str) -> Option<Setting> {
    if key.split('.').any(|part| part == "*") {
        let mut parts = key.split('.');
        let first = parts.next()?;
        let rest: Vec<&str> = parts.collect();
        let mut reached = Vec::new();
        gathered(table, first, &rest, &mut reached);
        if reached.is_empty() {
            return None;
        }
        let mut items = Vec::new();
        for value in reached {
            match setting(value) {
                Setting::Text(text) => items.push(text),
                Setting::List(more) => items.extend(more),
                Setting::Table => {}
            }
        }
        return Some(Setting::List(items));
    }
    let mut parts = key.split('.');
    let mut value = table.get(parts.next()?)?;
    for part in parts {
        value = value.as_table()?.get(part)?;
    }
    Some(setting(value))
}

/// Each value of `table` that `part` and then `rest` reach, a `*` part
/// each key's.
fn gathered<'a>(
    table: &'a toml::Table,
    part: &str,
    rest: &[&str],
    reached: &mut Vec<&'a toml::Value>,
) {
    let values: Vec<&toml::Value> = if part == "*" {
        table.values().collect()
    } else {
        table.get(part).into_iter().collect()
    };
    for value in values {
        match (rest.split_first(), value.as_table()) {
            (None, _) => reached.push(value),
            (Some((next, more)), Some(inner)) => gathered(inner, next, more, reached),
            (Some(_), None) => {}
        }
    }
}

/// How `value` is set.
fn setting(value: &toml::Value) -> Setting {
    match value {
        toml::Value::String(text) => Setting::Text(text.clone()),
        toml::Value::Table(_) => Setting::Table,
        toml::Value::Array(items) => Setting::List(items.iter().map(scalar).collect()),
        other => Setting::Text(scalar(other)),
    }
}

/// `value` as text: a string as it is written, anything else as TOML
/// writes it.
fn scalar(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        toml::Value::Integer(number) => number.to_string(),
        toml::Value::Float(number) => number.to_string(),
        toml::Value::Boolean(flag) => flag.to_string(),
        toml::Value::Datetime(when) => when.to_string(),
        toml::Value::Array(_) | toml::Value::Table(_) => String::new(),
    }
}

/// The text the dotted `key` of `table` is set to; `None` where it is not
/// set to text.
fn text_of(table: &toml::Table, key: &str) -> Option<String> {
    match read(table, key)? {
        Setting::Text(text) => Some(text),
        Setting::List(_) | Setting::Table => None,
    }
}

impl fmt::Display for By {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Route(id) => write!(f, "route `{id}`"),
            Self::View(name) => write!(f, "view `{name}`"),
            Self::Rule(name) => write!(f, "rule `{name}`"),
            Self::MergeQueue(name) => write!(f, "merge queue `{name}`"),
        }
    }
}

/// `origin` with each `{key}` or `{key=default}` written as `table` sets
/// the key, else as its default; a `{key}` with neither stays as it is.
fn written(origin: &str, table: &toml::Table) -> String {
    let mut out = String::new();
    let mut rest = origin;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some(end) = closing(after) else {
            out.push('{');
            rest = after;
            continue;
        };
        let (key, default) = after[..end].split_once('=').unwrap_or((&after[..end], ""));
        match text_of(table, key) {
            Some(value) => out.push_str(&shown(&value)),
            None if !default.is_empty() => out.push_str(&written(default, table)),
            None => {
                out.push('{');
                out.push_str(key);
                out.push('}');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Where in `text` the `}` closing a `{` just before it stands, past any
/// pair nested in it.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0_usize;
    for (at, character) in text.char_indices() {
        match character {
            '{' => depth += 1,
            '}' if depth == 0 => return Some(at),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// `value` as an origin shows it: a URL by its scheme, host, port and path
/// alone, never a user, password, query or fragment it carries.
fn shown(value: &str) -> String {
    Address::parse(value).map_or_else(
        || value.to_owned(),
        |address| {
            format!(
                "{}{}",
                address.origin(),
                address.path().trim_end_matches('/')
            )
        },
    )
}

#[cfg(test)]
mod tests;
