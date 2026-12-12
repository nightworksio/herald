//! Each placeholder the file writes, found before its sections are read,
//! and the value of its key's shape the config is checked with in its
//! place (ADR-0006).

use std::borrow::Cow;
use std::collections::BTreeMap;

use herald_core::{DestinationName, RouteId};
use herald_kinds::{StandIn, named};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::variables::{Read, unset};
use super::{Loader, Value};
use crate::unfilled::{Holder, Unfilled, placeholder};

/// The key of a GitHub App's table its client id is written at.
pub(super) const GITHUB_APP: &[StandIn] = &[StandIn {
    key: "client_id",
    value: named,
}];

/// The key of `[status]` the client id its sign-in reads with is written at.
pub(super) const STATUS: &[StandIn] = &[StandIn {
    key: "sign_in.client_id",
    value: named,
}];

/// The keys of a person's table their id on each destination is written at.
pub(super) const PERSON: &[StandIn] = &[StandIn {
    key: "chat.*",
    value: named,
}];

/// The section the file writes its templates in, whose text is never a
/// placeholder, though a variable it reads that is not set is a value
/// still to fill.
const TEMPLATES: &str = "templates";

/// Each placeholder `root`, the file's table, writes, in the order the file
/// writes them, each with where it is written, its key, the variable of
/// `reads` not set that it stands in for, and what holds it; in
/// `[templates]`, only each variable not set.
pub(super) fn scanned(root: &DeTable<'_>, reads: &[Read]) -> Vec<(usize, Unfilled)> {
    let mut found = Vec::new();
    for (key, value) in root {
        let section = key.get_ref().as_ref();
        if section == TEMPLATES {
            let mut written = Vec::new();
            found_in(value, section, &Holder::Config, &mut written);
            found.extend(
                written
                    .into_iter()
                    .filter(|(at, _)| unset(reads, *at).is_some()),
            );
            continue;
        }
        match (section, value.get_ref()) {
            ("routes", DeValue::Array(routes)) => {
                for (index, route) in routes.iter().enumerate() {
                    found_in(
                        route,
                        &format!("routes[{index}]"),
                        &held_by(route),
                        &mut found,
                    );
                }
            }
            ("boards" | "destinations", DeValue::Table(named)) => {
                for (name, table) in named {
                    let name = name.get_ref().as_ref();
                    let holder = if section == "boards" {
                        Holder::Board(name.to_owned())
                    } else {
                        Holder::Destination(DestinationName::new(name))
                    };
                    found_in(table, &format!("{section}.{name}"), &holder, &mut found);
                }
            }
            _ => found_in(value, section, &Holder::Config, &mut found),
        }
    }
    found.sort_by_key(|(at, _)| *at);
    for (at, value) in &mut found {
        value.variable = unset(reads, *at).map(str::to_owned);
    }
    found
}

/// What holds a placeholder of the route `route`: the route its `id`
/// names, or the config as a whole where it names none.
fn held_by(route: &Value<'_>) -> Holder {
    route
        .get_ref()
        .get("id")
        .and_then(|id| id.get_ref().as_str())
        .map_or(Holder::Config, |id| Holder::Route(RouteId::new(id)))
}

/// Each placeholder of `value`, written at `path` and held by `holder`,
/// with where the file writes it, into `found`.
fn found_in(value: &Value<'_>, path: &str, holder: &Holder, found: &mut Vec<(usize, Unfilled)>) {
    match value.get_ref() {
        DeValue::String(text) if placeholder(text) => found.push((
            value.span().start,
            Unfilled {
                key: path.to_owned(),
                placeholder: text.as_ref().to_owned(),
                variable: None,
                holder: holder.clone(),
                stand_in: None,
            },
        )),
        DeValue::Table(table) => {
            for (key, child) in table {
                found_in(child, &format!("{path}.{}", key.get_ref()), holder, found);
            }
        }
        DeValue::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                found_in(item, &format!("{path}[{index}]"), holder, found);
            }
        }
        _ => {}
    }
}

/// Whether the key `at` is one `key` names, `*` naming any one key.
fn keyed(key: &str, at: &str) -> bool {
    let (mut names, mut steps) = (key.split('.'), at.split('.'));
    loop {
        match (names.next(), steps.next()) {
            (None, None) => return true,
            (Some(name), Some(step)) if name == ANY || name == step => {}
            _ => return false,
        }
    }
}

/// The step of a stand-in's key that names any one key.
const ANY: &str = "*";

/// The number of each placeholder of `found` by where the file writes it,
/// each text numbered once in the order the file first writes it, so the
/// same placeholder stands in as the same value and two apart as two.
pub(super) fn numbered(found: &[(usize, Unfilled)]) -> BTreeMap<usize, usize> {
    let mut texts = BTreeMap::new();
    found
        .iter()
        .map(|(at, value)| {
            let next = texts.len();
            (
                *at,
                *texts.entry(value.placeholder.as_str()).or_insert(next),
            )
        })
        .collect()
}

impl Loader<'_> {
    /// Each value of `found` still to fill, with the value its placeholder
    /// stood in as, in the order the file writes them.
    pub(super) fn unfilled(&mut self, found: Vec<(usize, Unfilled)>) -> Vec<Unfilled> {
        found
            .into_iter()
            .map(|(at, value)| Unfilled {
                stand_in: self.stood.remove(&at),
                ..value
            })
            .collect()
    }

    /// `value`, a table, with each placeholder `herald.toml` writes at a
    /// key of `stand_ins` replaced by the value that key's placeholder
    /// stands in as; one a preset writes is read as it is.
    pub(crate) fn stood_in<'i>(&mut self, value: Value<'i>, stand_ins: &[StandIn]) -> Value<'i> {
        self.value_stood_in(value, "", stand_ins)
    }

    /// `table`, under the key `within`, with each placeholder at a key of
    /// `stand_ins` stood in for.
    fn table_stood_in<'i>(
        &mut self,
        table: DeTable<'i>,
        within: &str,
        stand_ins: &[StandIn],
    ) -> DeTable<'i> {
        table
            .into_iter()
            .map(|(key, child)| {
                let at = if within.is_empty() {
                    key.get_ref().to_string()
                } else {
                    format!("{within}.{}", key.get_ref())
                };
                (key, self.value_stood_in(child, &at, stand_ins))
            })
            .collect()
    }

    /// `value`, at the key `at`, stood in for where it is a placeholder, or
    /// holds one, at a key of `stand_ins`, each stand-in kept by where the
    /// file writes its placeholder.
    fn value_stood_in<'i>(
        &mut self,
        value: Value<'i>,
        at: &str,
        stand_ins: &[StandIn],
    ) -> Value<'i> {
        let span = value.span();
        let stand_in = stand_ins.iter().find(|stand_in| keyed(stand_in.key, at));
        let stood = match (value.into_inner(), stand_in) {
            (DeValue::String(text), Some(stand_in)) => match self.numbers.get(&span.start) {
                Some(&number) => {
                    let stood = (stand_in.value)(number);
                    self.stood.insert(span.start, stood.clone());
                    DeValue::String(Cow::Owned(stood))
                }
                None => DeValue::String(text),
            },
            (DeValue::Array(items), _) => DeValue::Array(
                items
                    .into_iter()
                    .map(|item| self.value_stood_in(item, at, stand_ins))
                    .collect(),
            ),
            (DeValue::Table(table), _) => DeValue::Table(self.table_stood_in(table, at, stand_ins)),
            (other, _) => other,
        };
        Spanned::new(span, stood)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_in_s_key_names_its_steps_and_any_one_for_a_star() {
        assert!(keyed("channel", "channel"));
        assert!(keyed(
            "interactions.application",
            "interactions.application"
        ));
        assert!(keyed("chat.*", "chat.agency"));
        assert!(!keyed("chat.*", "chat"));
        assert!(!keyed("chat.*", "chat.agency.more"));
        assert!(!keyed("channel", "forum"));
    }
}
