use std::fmt;

use herald_core::Lines;

/// One mistake in the config: where it is, the key it is under, and what to
/// write instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    /// The line, counted from one.
    pub line: usize,
    /// The column, counted from one, in characters.
    pub column: usize,
    /// The key's path, such as `routes[0].destination`; empty for the file.
    pub path: String,
    /// What is wrong, and what to write instead.
    pub message: String,
}

/// Every mistake in one config file, in the order they appear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errors {
    /// The file, as it was named.
    pub file: String,
    /// The mistakes.
    pub errors: Vec<ConfigError>,
}

impl Errors {
    /// Each mistake on a line of its own: the file, its line and column,
    /// the key it is under where it is under one, and what is wrong.
    #[must_use]
    pub fn lines(&self) -> Lines {
        self.errors
            .iter()
            .map(|error| {
                let path = if error.path.is_empty() {
                    String::new()
                } else {
                    format!("{}: ", error.path)
                };
                format!(
                    "{}:{}:{} {path}{}",
                    self.file, error.line, error.column, error.message
                )
            })
            .collect()
    }
}

impl From<Errors> for Lines {
    fn from(errors: Errors) -> Self {
        errors.lines()
    }
}

impl fmt::Display for Errors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.lines().fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_read_one_a_line_with_their_place_and_key() {
        let errors = Errors {
            file: crate::CONFIG.to_owned(),
            errors: vec![
                ConfigError {
                    line: 17,
                    column: 15,
                    path: "routes[0].destination".to_owned(),
                    message: "no destination is named \"x\"".to_owned(),
                },
                ConfigError {
                    line: 1,
                    column: 1,
                    path: String::new(),
                    message: "bad".to_owned(),
                },
            ],
        };
        assert_eq!(
            Lines::from(errors.clone()).parts(),
            [
                "herald.toml:17:15 routes[0].destination: no destination is named \"x\"",
                "herald.toml:1:1 bad"
            ]
        );
        assert_eq!(
            errors.to_string(),
            "herald.toml:17:15 routes[0].destination: no destination is named \"x\"\nherald.toml:1:1 bad"
        );
    }
}
