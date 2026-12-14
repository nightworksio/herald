use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_secret::{Secret, SecretError, Secrets};

/// Secrets from a map, keeping each name asked for, in order, in a list
/// its clones share.
#[derive(Debug, Clone, Default)]
pub struct FakeSecrets {
    values: BTreeMap<String, String>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl FakeSecrets {
    /// The secrets with `name` set to `value`.
    #[must_use]
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.values.insert(name.to_owned(), value.to_owned());
        self
    }

    /// Each name asked for, in order, set or not.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Secrets for FakeSecrets {
    async fn get(&self, name: &str) -> Result<Secret<String>, SecretError> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name.to_owned());
        self.values
            .get(name)
            .map(|value| Secret::named(name, value.clone()))
            .ok_or_else(|| SecretError::Missing {
                name: name.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_set_is_read_and_one_not_set_is_missing_and_each_name_asked_is_kept() {
        let secrets = FakeSecrets::default().with("TOKEN", "hunter2");
        let seen = secrets.clone();
        let secret = pollster::block_on(secrets.get("TOKEN")).unwrap();
        assert_eq!(secret.expose(), "hunter2");
        assert_eq!(
            pollster::block_on(secrets.get("OTHER")),
            Err(SecretError::Missing {
                name: "OTHER".to_owned()
            })
        );
        assert_eq!(seen.asked(), ["TOKEN", "OTHER"]);
    }
}
