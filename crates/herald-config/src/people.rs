//! The people the operator names, each by their id on each chat
//! destination and their login on each forge: the only way a press on a
//! post is tied to a forge account (ADR-0098), and the one person a route
//! mentions by an attribute of its event is named (ADR-0115).

use std::collections::BTreeMap;
use std::fmt;

use herald_core::{Attribute, DestinationName, Event};
use schemars::JsonSchema;
use serde::Deserialize;

/// The most people a config names.
pub const MOST_PEOPLE: usize = 1_000;

/// A person, as `[people.<name>]` writes them.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "Person")]
pub(crate) struct PersonFile {
    /// Their id on each destination, by the destination's name, exactly
    /// as the platform names them: a Slack member id such as
    /// `U0123456789` in the destination's team, a Discord user id, a
    /// Matrix id with its server such as `@ada:example.org`, or a Teams
    /// member's Microsoft Entra object id; on an email destination, the
    /// address a route mentioning them mails.
    #[serde(default)]
    pub(crate) chat: BTreeMap<String, String>,
    /// Their login on each forge, by the forge's host, such as
    /// `{ "github.com" = "ada" }`.
    #[serde(default)]
    pub(crate) forge: BTreeMap<String, String>,
}

/// A person the operator names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Person {
    /// Their id on each destination.
    pub chat: BTreeMap<DestinationName, String>,
    /// Their login on each forge, by the forge's host and port where it is
    /// not https's.
    pub forge: BTreeMap<String, String>,
}

/// Every person the operator names, by name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct People(pub BTreeMap<String, Person>);

impl People {
    /// The person whose id on `destination` is `user`, and their name.
    #[must_use]
    pub fn on(&self, destination: &DestinationName, user: &str) -> Option<(&str, &Person)> {
        self.0
            .iter()
            .find(|(_, person)| person.chat.get(destination).map(String::as_str) == Some(user))
            .map(|(name, person)| (name.as_str(), person))
    }

    /// The name and the id on `destination` of the one person `event` names
    /// by its `attribute`, which a route mentions them by (ADR-0115).
    ///
    /// # Errors
    ///
    /// Why the event names no person herald can mention there.
    pub fn mentioned<'p>(
        &'p self,
        destination: &DestinationName,
        (event, attribute): (&Event, &str),
    ) -> Result<(&'p str, &'p str), Unmentioned> {
        let Some(Attribute::Text(name)) = event.attribute(attribute) else {
            return Err(Unmentioned::Unnamed(attribute.to_owned()));
        };
        let (named, person) = self
            .0
            .get_key_value(name)
            .ok_or_else(|| Unmentioned::Unknown(name.clone()))?;
        person
            .chat
            .get(destination)
            .map(|id| (named.as_str(), id.as_str()))
            .ok_or_else(|| Unmentioned::Unreached {
                person: name.clone(),
                destination: destination.clone(),
            })
    }
}

/// Why an event names no person a route can mention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unmentioned {
    /// It carries no text in the attribute the route reads.
    Unnamed(String),
    /// `[people]` names no one by its name.
    Unknown(String),
    /// The person has no id on the route's destination.
    Unreached {
        /// The person.
        person: String,
        /// The destination.
        destination: DestinationName,
    },
}

impl fmt::Display for Unmentioned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unnamed(attribute) => write!(
                f,
                "the event names no person in its attribute \"{attribute}\", which the route mentions one by; give it"
            ),
            Self::Unknown(person) => write!(
                f,
                "the event names the person \"{person}\", whom [people] does not name; name one of [people], or add [people.{person}]"
            ),
            Self::Unreached {
                person,
                destination,
            } => write!(
                f,
                "the person \"{person}\" has no id on the destination \"{destination}\"; add it under [people.{person}] chat",
                destination = destination.as_str()
            ),
        }
    }
}
