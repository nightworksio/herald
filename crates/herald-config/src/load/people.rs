//! `[people]`: each person the operator names, by their id on each
//! destination that takes presses or names a person in a post, and their
//! login on each forge (ADR-0098, ADR-0115).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use herald_core::{Address, DestinationName};
use herald_kinds::Destination;

use super::{Loader, Value};
use crate::people::{MOST_PEOPLE, People, Person, PersonFile};

/// The longest id or login a person is named by.
const LONGEST_NAME: usize = 255;

/// Whether `name` can be an id or a login: printable ASCII with no space,
/// at most [`LONGEST_NAME`] bytes.
fn written(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && name.bytes().all(|byte| byte.is_ascii_graphic())
}

impl Loader<'_> {
    /// Each person of `[people]`, by name.
    pub(super) fn people(
        &mut self,
        value: Option<Value<'_>>,
        destinations: &BTreeMap<DestinationName, (Destination, Range<usize>)>,
    ) -> People {
        let span = value.as_ref().map_or(0..0, Value::span);
        let named = self.named(value, "people");
        if named.len() > MOST_PEOPLE {
            self.error(
                &span,
                "people",
                format!("a config names at most {MOST_PEOPLE} people"),
            );
        }
        let mut people = BTreeMap::new();
        let mut taken = BTreeSet::new();
        for (name, value) in named {
            let path = format!("people.{name}");
            let span = value.span();
            let value = self.stood_in(value, super::unfilled::PERSON);
            let Some(file) = self.typed::<PersonFile>(value, &path) else {
                continue;
            };
            let mut person = Person::default();
            for (destination, id) in file.chat {
                let at = format!("{path}.chat.{destination}");
                let destination = DestinationName::new(destination);
                let why = match destinations.get(&destination) {
                    None => Some("no destination of that name is configured".to_owned()),
                    Some((configured, _)) => match (configured.workspace(), configured.person(&id))
                    {
                        (Ok(_), _) | (_, Ok(())) => None,
                        (Err(pressed), Err(named)) => Some(format!("{pressed}; and {named}")),
                    },
                };
                if let Some(why) = why {
                    self.error(&span, &at, why);
                } else if !written(&id) {
                    self.error(
                        &span,
                        &at,
                        format!(
                            "an id is printable ASCII with no space, at most {LONGEST_NAME} bytes; give it as the platform names the person"
                        ),
                    );
                } else if !taken.insert((destination.clone(), id.clone())) {
                    self.error(
                        &span,
                        &at,
                        "another person is named by this id on this destination; name each person once",
                    );
                } else {
                    person.chat.insert(destination, id);
                }
            }
            for (host, login) in file.forge {
                let at = format!("{path}.forge.{host}");
                if Address::parse(&format!("https://{host}"))
                    .is_none_or(|address| address.authority() != host)
                {
                    self.error(
                        &span,
                        &at,
                        "it is not a forge's host; give it as the forge's address names it, such as \"github.com\"",
                    );
                } else if !written(&login) {
                    self.error(
                        &span,
                        &at,
                        format!(
                            "a login is printable ASCII with no space, at most {LONGEST_NAME} bytes"
                        ),
                    );
                } else {
                    person.forge.insert(host, login);
                }
            }
            people.insert(name, person);
        }
        People(people)
    }
}
