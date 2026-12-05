//! A value still to fill: a whole string written `"<…>"`, or one read from
//! a variable not set on the host, which the config is checked with and no
//! run reads (ADR-0006).

use std::collections::BTreeSet;

use herald_core::{DestinationName, RouteId, SourceName};

use crate::Config;

/// What opens a placeholder.
const OPEN: char = '<';
/// What closes a placeholder.
const CLOSE: char = '>';

/// Whether `text` is a placeholder: `<`, then one or more characters none
/// of which is `<`, `>` or a control character, then `>`, and nothing else.
#[must_use]
pub fn placeholder(text: &str) -> bool {
    text.strip_prefix(OPEN)
        .and_then(|rest| rest.strip_suffix(CLOSE))
        .is_some_and(|within| {
            !within.is_empty()
                && !within.chars().any(|character| {
                    character == OPEN || character == CLOSE || character.is_control()
                })
        })
}

/// A value of the config still to fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfilled {
    /// The key it is written at, such as `routes[2].channel`.
    pub key: String,
    /// The placeholder written there, such as `<the channel's id>`, or
    /// `<NAME>` where it reads the variable `NAME`.
    pub placeholder: String,
    /// The variable it reads, not set on the host, where it reads one.
    pub variable: Option<String>,
    /// What holds it, and so what no run reads until it is filled.
    pub holder: Holder,
}

/// What holds a value still to fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    /// A route of `[[routes]]`, by its id.
    Route(RouteId),
    /// A board, by its name.
    Board(String),
    /// A destination, by its name, with every route to it.
    Destination(DestinationName),
    /// The config as a whole: a key no one route or destination holds.
    Config,
}

impl Unfilled {
    /// The value as one line: its key, its placeholder and what no run
    /// reads until it is filled.
    #[must_use]
    pub fn line(&self) -> String {
        let waits = match &self.holder {
            Holder::Route(id) => format!("the route {} runs", id.as_str()),
            Holder::Board(name) => format!("the board {name} runs"),
            Holder::Destination(name) => {
                format!("the destination {} and each route to it run", name.as_str())
            }
            Holder::Config => "herald runs".to_owned(),
        };
        match &self.variable {
            Some(name) => format!(
                "{} is still to fill: it reads the variable {name}, which is not set; {waits} once it is.",
                self.key
            ),
            None => format!(
                "{} is still to fill: \"{}\"; {waits} once it is.",
                self.key, self.placeholder
            ),
        }
    }
}

impl Config {
    /// A line for each value still to fill that keeps a route, board or
    /// destination out of a run, in the order the file writes them.
    #[must_use]
    pub fn left_out(&self) -> Vec<String> {
        self.unfilled
            .iter()
            .filter(|value| value.holder != Holder::Config)
            .map(Unfilled::line)
            .collect()
    }

    /// The config a run reads: without each route, board and destination
    /// holding a value still to fill, each route to such a destination
    /// among them, and each report only those routes took; with a line for
    /// each value that keeps one out.
    ///
    /// # Errors
    ///
    /// Each value still to fill that no one route, board or destination
    /// holds, one line each: no run reads such a config.
    pub fn filled(mut self) -> Result<(Self, Vec<String>), String> {
        let lines = self.left_out();
        let unfilled = std::mem::take(&mut self.unfilled);
        let whole: Vec<String> = unfilled
            .iter()
            .filter(|value| value.holder == Holder::Config)
            .map(Unfilled::line)
            .collect();
        if !whole.is_empty() {
            return Err(whole.join("\n"));
        }
        let mut routes: BTreeSet<RouteId> = unfilled
            .iter()
            .filter_map(|value| match &value.holder {
                Holder::Route(id) => Some(id.clone()),
                Holder::Board(name) => Some(RouteId::new(name)),
                Holder::Destination(_) | Holder::Config => None,
            })
            .collect();
        let destinations: BTreeSet<DestinationName> = unfilled
            .iter()
            .filter_map(|value| match &value.holder {
                Holder::Destination(name) => Some(name.clone()),
                Holder::Route(_) | Holder::Board(_) | Holder::Config => None,
            })
            .collect();
        routes.extend(
            self.routes
                .iter()
                .filter(|route| destinations.contains(&route.route.destination))
                .map(|route| route.route.id.clone()),
        );
        let (out, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.routes)
            .into_iter()
            .partition(|route| routes.contains(&route.route.id));
        self.routes = kept;
        let taken = |sources: &[SourceName], name: &str| {
            sources.iter().any(|source| source.as_str() == name)
        };
        self.reports.retain(|name, _| {
            !out.iter()
                .any(|route| taken(&route.route.filter.sources, name))
                || self
                    .routes
                    .iter()
                    .any(|route| taken(&route.route.filter.sources, name))
        });
        self.destinations
            .retain(|name, _| !destinations.contains(name));
        for app in self.apps.values_mut() {
            app.routes.retain(|id| !routes.contains(id));
        }
        Ok((self, lines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placeholder_is_a_whole_value_written_in_angle_brackets() {
        for written in ["<the channel's id>", "<x>", "<owner's Discord user id>"] {
            assert!(placeholder(written), "{written}");
        }
        for written in [
            "",
            "<>",
            "<a",
            "a>",
            "notices-<site id>",
            "Name <a@example.org>",
            "<<a>>",
            "<a>b>",
            "<a\tb>",
        ] {
            assert!(!placeholder(written), "{written}");
        }
    }

    #[test]
    fn each_value_still_to_fill_is_told_with_what_waits_for_it() {
        let line = |holder| {
            Unfilled {
                key: "k".to_owned(),
                placeholder: "<v>".to_owned(),
                variable: None,
                holder,
            }
            .line()
        };
        assert_eq!(
            line(Holder::Route(RouteId::new("r"))),
            "k is still to fill: \"<v>\"; the route r runs once it is."
        );
        assert_eq!(
            line(Holder::Board("b".to_owned())),
            "k is still to fill: \"<v>\"; the board b runs once it is."
        );
        assert_eq!(
            line(Holder::Destination(DestinationName::new("d"))),
            "k is still to fill: \"<v>\"; the destination d and each route to it run once it is."
        );
        assert_eq!(
            line(Holder::Config),
            "k is still to fill: \"<v>\"; herald runs once it is."
        );
        let read = Unfilled {
            key: "k".to_owned(),
            placeholder: "<V>".to_owned(),
            variable: Some("V".to_owned()),
            holder: Holder::Config,
        };
        assert_eq!(
            read.line(),
            "k is still to fill: it reads the variable V, which is not set; herald runs once it is."
        );
    }
}
