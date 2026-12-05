//! Each value `herald.toml` reads from the host's environment, written
//! `{ env = "NAME" }`, read before its sections are (ADR-0006).

use std::borrow::Cow;
use std::ops::Range;

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::secrets::Secrets;
use super::{Loader, Value, contains};
use crate::files::Files;
use crate::variables::{ENV, UNREAD, Variable, variable_name};

/// How a value read from the environment is written.
const WRITTEN: &str = "a value read from the host's environment is written { env = \"NAME\" }, NAME being letters, digits and _, not starting with a digit";

/// Why a secret is never read from a variable.
const SECRET: &str = "a secret is never read from a variable: write { secret = \"NAME\" }, naming where the platform keeps it";

/// What the host gives a value read from its environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Given {
    /// The variable's value.
    Set,
    /// Nothing: the variable is not set, or is empty.
    Unset,
    /// Nothing: the value is refused, and why is told once.
    Refused,
}

/// A value the file reads from the host's environment: where it writes
/// it, the key and variable, and what the host gave.
#[derive(Debug, Clone)]
pub(super) struct Read {
    span: Range<usize>,
    key: String,
    name: String,
    given: Given,
}

impl Read {
    /// The value read, where the host's environment gave one or none.
    fn variable(&self) -> Option<Variable> {
        (self.given != Given::Refused).then(|| Variable {
            key: self.key.clone(),
            name: self.name.clone(),
            set: self.given == Given::Set,
        })
    }

    /// `message`, a mistake found at the value, saying the variable it
    /// reads; none where the value is refused, as why is told already.
    fn told(&self, message: &str) -> Option<String> {
        let name = &self.name;
        match self.given {
            Given::Refused => None,
            _ if message.starts_with(herald_core::SECRET_FORM) => Some(SECRET.to_owned()),
            Given::Set => Some(format!("{message}; it is read from the variable {name}")),
            Given::Unset => Some(format!(
                "{message}; it is read from the variable {name}, which is not set"
            )),
        }
    }
}

/// Each value of `reads` the host gave or left unset.
pub(super) fn variables(reads: &[Read]) -> Vec<Variable> {
    reads.iter().filter_map(Read::variable).collect()
}

/// The variable not set that the value written at `at` reads, where it
/// reads one.
pub(super) fn unset(reads: &[Read], at: usize) -> Option<&str> {
    reads
        .iter()
        .find(|read| read.given == Given::Unset && read.span.start == at)
        .map(|read| read.name.as_str())
}

/// The value read from the variable `name`, written at `span` at the key
/// `path` and refused, standing in as an empty text.
fn refused<'i>(span: &Range<usize>, path: &str, name: String) -> (Read, Value<'i>) {
    let read = Read {
        span: span.clone(),
        key: path.to_owned(),
        name,
        given: Given::Refused,
    };
    (
        read,
        Spanned::new(span.clone(), DeValue::String(Cow::Borrowed(""))),
    )
}

/// The host's environment, through `files`, and the secrets the file names,
/// by name, with each key naming them.
type Hosted<'h> = (&'h dyn Files, &'h Secrets);

impl Loader<'_> {
    /// `root`, the file's table, with each `{ env = "NAME" }` replaced by
    /// the variable's value on the host `hosted` gives, or by the
    /// placeholder `<NAME>` where it is not set, with each value read.
    pub(super) fn environment<'i>(
        &mut self,
        root: DeTable<'i>,
        hosted: Hosted<'_>,
    ) -> (DeTable<'i>, Vec<Read>) {
        let mut reads = Vec::new();
        let root = root
            .into_iter()
            .map(|(key, value)| {
                let path = key.get_ref().to_string();
                (key, self.value_read(value, &path, hosted, &mut reads))
            })
            .collect();
        (root, reads)
    }

    /// `value`, at the key `path`, with each value it reads from the
    /// environment read into `reads`.
    fn value_read<'i>(
        &mut self,
        value: Value<'i>,
        path: &str,
        hosted: Hosted<'_>,
        reads: &mut Vec<Read>,
    ) -> Value<'i> {
        let span = value.span();
        let read = match value.into_inner() {
            DeValue::Table(mut table) => {
                if table.len() == 1
                    && let Some(named) = table.remove(ENV)
                {
                    let (read, value) = self.variable_read(&span, &named, path, hosted);
                    reads.push(read);
                    return value;
                }
                DeValue::Table(
                    table
                        .into_iter()
                        .map(|(key, child)| {
                            if UNREAD.contains(&key.get_ref().as_ref()) {
                                return (key, child);
                            }
                            let at = format!("{path}.{}", key.get_ref());
                            let child = self.value_read(child, &at, hosted, reads);
                            (key, child)
                        })
                        .collect(),
                )
            }
            DeValue::Array(items) => DeValue::Array(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| {
                        self.value_read(item, &format!("{path}[{index}]"), hosted, reads)
                    })
                    .collect(),
            ),
            other => other,
        };
        Spanned::new(span, read)
    }

    /// The value `{ env = named }`, written at `span` at the key `path`,
    /// reads on the host `hosted` gives, and what it reads.
    fn variable_read<'i>(
        &mut self,
        span: &Range<usize>,
        named: &Value<'_>,
        path: &str,
        (files, secrets): Hosted<'_>,
    ) -> (Read, Value<'i>) {
        let at = format!("{path}.{ENV}");
        let Some(name) = named
            .get_ref()
            .as_str()
            .filter(|name| variable_name(name))
            .map(str::to_owned)
        else {
            self.error(&named.span(), &at, WRITTEN);
            return refused(span, path, String::new());
        };
        if let Some(keys) = secrets.get(&name) {
            self.error(
                &named.span(),
                &at,
                format!(
                    "{name} names a secret, at {}; a secret is never read as a value, so read another variable",
                    keys.join(", ")
                ),
            );
            return refused(span, path, name);
        }
        let (given, text) = match files.variable(&name).filter(|value| !value.is_empty()) {
            Some(value) => (Given::Set, value),
            None => (Given::Unset, format!("<{name}>")),
        };
        let read = Read {
            span: span.clone(),
            key: path.to_owned(),
            name,
            given,
        };
        (
            read,
            Spanned::new(span.clone(), DeValue::String(Cow::Owned(text))),
        )
    }

    /// `message`, a mistake found at `span`, saying the variable the value
    /// there reads where it reads one; none where why is told already.
    pub(super) fn read_at(&self, span: &Range<usize>, message: String) -> Option<String> {
        match self.reads.iter().find(|read| contains(&read.span, span)) {
            Some(read) => read.told(&message),
            None => Some(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(given: Given) -> Read {
        Read {
            span: 0..1,
            key: "k".to_owned(),
            name: "V".to_owned(),
            given,
        }
    }

    #[test]
    fn a_mistake_at_a_value_read_says_its_variable_and_a_secret_is_never_one() {
        assert_eq!(
            read(Given::Set).told("bad").as_deref(),
            Some("bad; it is read from the variable V")
        );
        assert_eq!(
            read(Given::Unset).told("bad").as_deref(),
            Some("bad; it is read from the variable V, which is not set")
        );
        assert_eq!(read(Given::Refused).told("bad"), None);
        assert_eq!(
            read(Given::Set).told(herald_core::SECRET_FORM).as_deref(),
            Some(SECRET)
        );
        assert_eq!(read(Given::Refused).variable(), None);
        assert_eq!(
            read(Given::Unset).variable(),
            Some(Variable {
                key: "k".to_owned(),
                name: "V".to_owned(),
                set: false,
            })
        );
    }
}
