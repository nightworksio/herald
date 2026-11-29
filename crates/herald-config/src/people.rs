//! The people the operator names, each by their id on each chat
//! destination and their login on each forge: the only way a press on a
//! post is tied to a forge account (ADR-0098).

use std::collections::BTreeMap;

use herald_core::DestinationName;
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
    /// member's Microsoft Entra object id.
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
}
