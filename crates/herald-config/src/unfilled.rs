//! A value still to fill: a whole string written `"<…>"`, or one read from
//! a variable not set on the host, which the config is checked with and no
//! run reads (ADR-0006).

use std::collections::{BTreeMap, BTreeSet};

use herald_core::{DestinationName, RouteId, SourceName};

use crate::Config;

/// What opens a placeholder.
const OPEN: char = '<';
/// What closes a placeholder.
const CLOSE: char = '>';
/// What follows the keys a stand-in is named by.
const STILL_TO_FILL: &str = ", still to fill";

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
    /// The value of its key's shape the config is checked with in its
    /// place, where its key's platform issues the value.
    pub stand_in: Option<String>,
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
    /// `text` with each value a placeholder stands in as named by the keys
    /// it stands in at, still to fill, so no stand-in reads as a value the
    /// config holds (ADR-0006).
    #[must_use]
    pub fn unstood(&self, text: &str) -> String {
        unstood(text, &self.unfilled)
    }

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

/// Whether `character` is one a value is written with: a letter, a digit,
/// `-` or `_`.
fn joining(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '-' | '_')
}

/// Whether `beside`, the characters beside a stand-in going away from it,
/// join it to a longer value: one it is written with, or `.`, `@` or `:`
/// and then one.
fn joined(mut beside: impl Iterator<Item = char>) -> bool {
    match beside.next() {
        Some('.' | '@' | ':') => beside.next().is_some_and(joining),
        Some(next) => joining(next),
        None => false,
    }
}

/// `text` with each stand-in of `unfilled` that it writes as a whole value
/// named by the keys it stands in at, still to fill.
fn unstood(text: &str, unfilled: &[Unfilled]) -> String {
    let mut stood: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for value in unfilled {
        if let Some(stand_in) = &value.stand_in {
            stood.entry(stand_in).or_default().push(&value.key);
        }
    }
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(next) = rest.chars().next() {
        let free = !joined(text[..text.len() - rest.len()].chars().rev());
        let found = stood.iter().find(|(stand_in, _)| {
            free && rest
                .strip_prefix(*stand_in)
                .is_some_and(|after| !joined(after.chars()))
        });
        if let Some((stand_in, keys)) = found {
            shown.push_str(&keys.join(" and "));
            shown.push_str(STILL_TO_FILL);
            rest = &rest[stand_in.len()..];
        } else {
            shown.push(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    shown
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
                stand_in: None,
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
            stand_in: None,
        };
        assert_eq!(
            read.line(),
            "k is still to fill: it reads the variable V, which is not set; herald runs once it is."
        );
    }

    fn stood(key: &str, stand_in: &str) -> Unfilled {
        Unfilled {
            key: key.to_owned(),
            placeholder: "<v>".to_owned(),
            variable: None,
            holder: Holder::Config,
            stand_in: Some(stand_in.to_owned()),
        }
    }

    #[test]
    fn a_stand_in_written_as_a_whole_value_is_named_by_its_keys_still_to_fill() {
        let unfilled = [
            stood("sources.sites.approve_sign_in.client_id", "unset-1"),
            stood("status.sign_in.client_id", "unset-1"),
            stood("destinations.mail.tenant", "unset-1.invalid"),
            stood("routes[0].channel", "00000000000000002"),
            Unfilled {
                stand_in: None,
                ..stood("routes[1].channel", "")
            },
        ];
        let both =
            "sources.sites.approve_sign_in.client_id and status.sign_in.client_id, still to fill";
        for (text, shown) in [
            (
                "through the GitHub App unset-1, which must hold".to_owned(),
                format!("through the GitHub App {both}, which must hold"),
            ),
            ("unset-1".to_owned(), both.to_owned()),
            ("(unset-1).".to_owned(), format!("({both}).")),
            (
                "at unset-1.invalid: ok".to_owned(),
                "at destinations.mail.tenant, still to fill: ok".to_owned(),
            ),
            (
                "https://unset-1.invalid/x".to_owned(),
                "https://destinations.mail.tenant, still to fill/x".to_owned(),
            ),
            (
                "channel 00000000000000002 é".to_owned(),
                "channel routes[0].channel, still to fill é".to_owned(),
            ),
        ] {
            assert_eq!(unstood(&text, &unfilled), shown, "{text}");
        }
        for kept in [
            "unset-10",
            "xunset-1",
            "unset-1x",
            "unset-1-a",
            "a_unset-1",
            "unset-1.invalidated",
            "a.unset-1",
            "a@unset-1",
            "a:unset-1",
            "unset-1@a",
            "unset-1:a",
            "100000000000000002",
            "no stand-in at all, é",
            "",
        ] {
            assert_eq!(unstood(kept, &unfilled), kept);
        }
        assert_eq!(unstood("unset-1", &[]), "unset-1");
    }
}
