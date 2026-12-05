//! A value the config reads from the host's environment, written
//! `{ env = "NAME" }` where text is written, a kind, a secret, a secret's
//! name and a preset's name aside (ADR-0006).

use crate::Config;

/// The key a value read from the environment names its variable at.
pub(crate) const ENV: &str = "env";

/// The keys no value is read from the environment at: a table's kind, a
/// secret's name and the preset a table adopts.
pub(crate) const UNREAD: [&str; 3] = ["kind", "secret", "use"];

/// Whether `name` names a variable: letters, digits and `_`, not starting
/// with a digit.
pub(crate) fn variable_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// A value the config reads from the host's environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// The key it is written at, such as `routes[2].channel`.
    pub key: String,
    /// The variable it reads.
    pub name: String,
    /// Whether the variable is set on this host: one that is not, or is
    /// empty, is a value still to fill.
    pub set: bool,
}

impl Variable {
    /// The value as one line: its key, the variable it reads, and whether
    /// that variable is set on this host.
    #[must_use]
    pub fn line(&self) -> String {
        let unset = if self.set {
            ""
        } else {
            ", not set on this host"
        };
        format!(
            "{} is read from the variable {}{unset}.",
            self.key, self.name
        )
    }
}

impl Config {
    /// A line for each value read from the host's environment, in the order
    /// the file writes them.
    #[must_use]
    pub fn read_from_env(&self) -> Vec<String> {
        self.variables.iter().map(Variable::line).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_s_name_is_letters_digits_and_underscores_not_led_by_a_digit() {
        for name in ["CHANNEL", "_X", "a1", "HERALD_RELEASES_CHANNEL"] {
            assert!(variable_name(name), "{name}");
        }
        for name in ["", "1A", "A-B", "A B", "Ä"] {
            assert!(!variable_name(name), "{name}");
        }
    }

    #[test]
    fn each_value_read_says_its_key_its_variable_and_whether_it_is_set() {
        let line = |set| {
            Variable {
                key: "routes[0].channel".to_owned(),
                name: "CHANNEL".to_owned(),
                set,
            }
            .line()
        };
        assert_eq!(
            line(true),
            "routes[0].channel is read from the variable CHANNEL."
        );
        assert_eq!(
            line(false),
            "routes[0].channel is read from the variable CHANNEL, not set on this host."
        );
    }
}
