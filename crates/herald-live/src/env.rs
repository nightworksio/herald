use std::collections::BTreeMap;
use std::fmt;

use crate::check::Failure;

/// The variables a run of the checks was started with, read once. A
/// variable set empty counts as unset, as GitHub Actions sets a secret its
/// environment does not hold.
pub struct Env {
    vars: BTreeMap<String, String>,
}

impl Env {
    /// The process's own environment.
    #[must_use]
    pub fn from_process() -> Self {
        Self::of(std::env::vars_os().filter_map(|(name, value)| {
            Some((name.into_string().ok()?, value.into_string().ok()?))
        }))
    }

    pub(crate) fn of(vars: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            vars: vars
                .into_iter()
                .filter(|(_, value)| !value.is_empty())
                .collect(),
        }
    }

    /// Each of `needs` this environment does not set.
    #[must_use]
    pub fn missing(&self, needs: &[&'static str]) -> Vec<&'static str> {
        needs
            .iter()
            .copied()
            .filter(|name| !self.vars.contains_key(*name))
            .collect()
    }

    /// The setting `name`, which is not a secret.
    pub(crate) fn var(&self, name: &str) -> Result<&str, Failure> {
        self.optional(name)
            .ok_or_else(|| Failure::new(format!("{name} is not set")))
    }

    /// The setting `name`, where it is set.
    pub(crate) fn optional(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str)
    }

    /// The secret `name`.
    pub(crate) fn secret(&self, name: &'static str) -> Result<Secret, Failure> {
        self.var(name).map(|value| Secret {
            name,
            value: value.to_owned(),
        })
    }
}

/// A secret's value and the variable it came from. It is shown by its name
/// alone, and its value reaches only a request or herald's environment.
#[derive(Clone)]
pub(crate) struct Secret {
    name: &'static str,
    value: String,
}

impl Secret {
    /// A secret the check made itself, given to herald as `name`.
    pub(crate) fn made(name: &'static str, value: String) -> Self {
        Self { name, value }
    }

    pub(crate) fn name(&self) -> &'static str {
        self.name
    }

    pub(crate) fn expose(&self) -> &str {
        &self.value
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "«{}»", self.name)
    }
}

/// `text` with every value of `secrets` replaced by its name.
pub(crate) fn scrubbed(text: &str, secrets: &[&Secret]) -> String {
    secrets.iter().fold(text.to_owned(), |text, secret| {
        text.replace(secret.expose(), &format!("«{}»", secret.name()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(vars: &[(&str, &str)]) -> Env {
        Env::of(
            vars.iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
        )
    }

    #[test]
    fn an_empty_variable_is_missing() {
        let env = env(&[("A", "1"), ("B", "")]);
        assert_eq!(env.missing(&["A", "B", "C"]), ["B", "C"]);
        assert_eq!(env.var("A"), Ok("1"));
        assert_eq!(env.var("B"), Err(Failure::new("B is not set")));
    }

    #[test]
    fn a_secret_shows_its_name_alone() {
        let secret = env(&[("TOKEN", "hunter2")]).secret("TOKEN").unwrap();
        assert_eq!(format!("{secret:?}"), "«TOKEN»");
        assert_eq!(
            scrubbed("sent hunter2 twice: hunter2", &[&secret]),
            "sent «TOKEN» twice: «TOKEN»"
        );
    }
}
