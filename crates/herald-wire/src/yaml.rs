//! A forge's workflow file read within bounds, through `lunarlight-yaml`,
//! as GitHub's reader reads one: a plain `<<` is the key it is written as,
//! each alias is the node it names, and one holding more than
//! [`MOST_VALUES`] values or nesting deeper than [`MOST_DEPTH`] levels
//! once its aliases are expanded is refused.

use std::fmt;

pub use lunarlight_yaml::{Document, Node};
use lunarlight_yaml::{Kind, Limits, MergeKeys, Options};

/// The most bytes of a document read.
pub const MOST_BYTES: u64 = 1_048_576;

/// The most values a document holds once its aliases are expanded.
pub const MOST_VALUES: usize = 100_000;

/// The deepest a document's tables and lists nest once its aliases are
/// expanded.
pub const MOST_DEPTH: usize = 64;

/// What a workflow file is read within.
#[must_use]
pub fn options() -> Options {
    Options::new()
        .limits(Limits::new().depth(MOST_DEPTH))
        .values(MOST_VALUES)
        .merge_keys(MergeKeys::Plain)
}

/// Why a document is not read, for `kind`, as `error` says it, worded as
/// a refusal of the file goes on.
#[must_use]
pub fn why(kind: Kind, error: &dyn fmt::Display) -> String {
    match kind {
        Kind::TooMany { .. } => {
            format!("which holds more than {MOST_VALUES} values once its aliases are expanded")
        }
        Kind::TooDeep { .. } => {
            format!("which nests deeper than {MOST_DEPTH} levels once its aliases are expanded")
        }
        Kind::Syntax => format!("which is not YAML ({error})"),
        _ => format!("which is not read ({error})"),
    }
}

/// The one document of `text`, none where it holds none, or why it is not
/// read.
///
/// # Errors
///
/// Where `text` is not YAML, holds more than one document, writes a tag or
/// a key twice, or holds too many values or nests too deep once its
/// aliases are expanded.
pub fn loaded(text: &str) -> Result<Option<Document>, String> {
    match lunarlight_yaml::read(text, &options()) {
        Ok(document) => Ok(Some(document)),
        Err(error) if error.reason() == Kind::Empty => Ok(None),
        Err(error) => Err(why(error.reason(), &error)),
    }
}

#[cfg(test)]
mod tests;
