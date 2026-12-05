//! A YAML document read within bounds, as a forge's workflow file is: its
//! events counted before it is loaded, each alias as the node it names, and
//! one holding more than [`MOST_VALUES`] values or nesting deeper than
//! [`MOST_DEPTH`] levels once its aliases are expanded refused.

use std::collections::HashMap;

use yaml_rust2::parser::{MarkedEventReceiver, Parser};
use yaml_rust2::scanner::Marker;
use yaml_rust2::{Event, YamlLoader};

pub use yaml_rust2::Yaml;

/// The most bytes of a document read.
pub const MOST_BYTES: u64 = 1_048_576;

/// The most values a document holds once its aliases are expanded.
pub const MOST_VALUES: usize = 100_000;

/// The deepest a document's tables and lists nest once its aliases are
/// expanded.
pub const MOST_DEPTH: usize = 64;

/// How many values a node holds once its aliases are expanded, and how many
/// levels of tables and lists it spans.
#[derive(Clone, Copy, Default)]
struct Spread {
    values: usize,
    levels: usize,
}

/// A table or a list open while a document is scanned: its anchor, the
/// values held before it, and the deepest level reached inside it.
#[derive(Default)]
struct Open {
    anchor: usize,
    before: usize,
    deepest: usize,
}

/// What a document's events say before it is loaded: the values held
/// so far, the tables and lists open, each anchor's spread, and why the
/// document is not loaded, where it is not.
#[derive(Default)]
struct Scanned {
    values: usize,
    open: Vec<Open>,
    anchors: HashMap<usize, Spread>,
    refused: Option<String>,
}

impl Scanned {
    /// Takes in a node of `spread` where the scan stands.
    fn reach(&mut self, spread: Spread) {
        self.values += spread.values;
        let deepest = self.open.len() + spread.levels;
        if let Some(open) = self.open.last_mut() {
            open.deepest = open.deepest.max(deepest);
        }
        if self.values > MOST_VALUES {
            self.refused = Some(format!(
                "which holds more than {MOST_VALUES} values once its aliases are expanded"
            ));
        } else if deepest > MOST_DEPTH {
            self.refused = Some(format!(
                "which nests deeper than {MOST_DEPTH} levels once its aliases are expanded"
            ));
        }
    }
}

impl MarkedEventReceiver for Scanned {
    fn on_event(&mut self, event: Event, _: Marker) {
        if self.refused.is_some() {
            return;
        }
        match event {
            Event::Alias(anchor) => {
                let spread = self.anchors.get(&anchor).copied().unwrap_or_default();
                self.reach(spread);
            }
            Event::Scalar(_, _, anchor, _) => {
                let spread = Spread {
                    values: 1,
                    levels: 0,
                };
                self.reach(spread);
                self.anchors.insert(anchor, spread);
            }
            Event::SequenceStart(anchor, _) | Event::MappingStart(anchor, _) => {
                self.reach(Spread {
                    values: 1,
                    levels: 1,
                });
                self.open.push(Open {
                    anchor,
                    before: self.values - 1,
                    deepest: self.open.len() + 1,
                });
            }
            Event::SequenceEnd | Event::MappingEnd => {
                let closed = self.open.pop().unwrap_or_default();
                if let Some(parent) = self.open.last_mut() {
                    parent.deepest = parent.deepest.max(closed.deepest);
                }
                let spread = Spread {
                    values: self.values - closed.before,
                    levels: closed.deepest - self.open.len(),
                };
                self.anchors.insert(closed.anchor, spread);
            }
            _ => {}
        }
    }
}

/// Why `text` is not loaded, where it is not: not YAML, or holding too many
/// values or nesting too deep once its aliases are expanded.
#[must_use]
pub fn refused(text: &str) -> Option<String> {
    let mut scanned = Scanned::default();
    if let Err(error) = Parser::new_from_str(text).load(&mut scanned, true) {
        return Some(format!("which is not YAML ({error})"));
    }
    scanned.refused
}

/// The first document of `text`, none where it holds none, or why it is
/// not loaded, as [`refused`] says.
///
/// # Errors
///
/// Where `text` is not YAML, or holds too many values or nests too deep
/// once its aliases are expanded.
pub fn loaded(text: &str) -> Result<Option<Yaml>, String> {
    if let Some(why) = refused(text) {
        return Err(why);
    }
    Ok(YamlLoader::load_from_str(text)
        .unwrap_or_default()
        .into_iter()
        .next())
}

/// The key `key` of `yaml`, where it is a table holding it.
#[must_use]
pub fn get<'y>(yaml: &'y Yaml, key: &str) -> Option<&'y Yaml> {
    yaml.as_hash()
        .and_then(|table| table.get(&Yaml::String(key.to_owned())))
}

#[cfg(test)]
mod tests;
