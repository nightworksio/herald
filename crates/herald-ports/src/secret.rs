use std::fmt;
use std::future::Future;

use jiff::Timestamp;
use zeroize::Zeroizing;

/// What every redacted secret is shown opening with, its name following.
pub const REDACTED: &str = "«secret:";

/// A secret's value, with the name the config gives it. Its `Debug` prints the
/// name alone, and it has no `Display`. Two secrets compare equal in time
/// that does not depend on where their values differ, and a value is
/// overwritten with zeroes when it is dropped.
#[derive(Clone, Eq)]
pub struct Secret {
    name: String,
    value: Zeroizing<String>,
    expires: Option<Timestamp>,
}

impl PartialEq for Secret {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && herald_core::same(self.value.as_bytes(), other.value.as_bytes())
    }
}

impl Secret {
    /// The secret `name`, whose value is `value`.
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: Zeroizing::new(value.into()),
            expires: None,
        }
    }

    /// The secret `name`, whose value is `value`, minted to be valid until
    /// `expires`.
    #[must_use]
    pub fn expiring(name: impl Into<String>, value: impl Into<String>, expires: Timestamp) -> Self {
        Self {
            expires: Some(expires),
            ..Self::new(name, value)
        }
    }

    /// When it stops being valid, where it was minted with an expiry.
    #[must_use]
    pub const fn expires(&self) -> Option<Timestamp> {
        self.expires
    }

    /// The name the config gives it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The value, for the adapter that sends it and nothing else.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.value
    }

    /// How the secret is shown wherever a value would be: `«secret:NAME»`.
    #[must_use]
    pub fn redacted(&self) -> String {
        format!("{REDACTED}{}»", self.name)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.redacted())
    }
}

/// One piece of a [`SecretText`]: plain, or a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// Plain text.
    Plain(String),
    /// A secret, redacted wherever the text is shown.
    Secret(Secret),
}

/// A text that may carry secrets: a URL or a header value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SecretText(Vec<Segment>);

impl SecretText {
    /// The plain text `text`.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self(vec![Segment::Plain(text.into())])
    }

    /// The secret `secret`, alone.
    #[must_use]
    pub fn secret(secret: Secret) -> Self {
        Self(vec![Segment::Secret(secret)])
    }

    /// The text followed by the plain `text`.
    #[must_use]
    pub fn then(mut self, text: impl Into<String>) -> Self {
        self.0.push(Segment::Plain(text.into()));
        self
    }

    /// The text followed by `secret`.
    #[must_use]
    pub fn then_secret(mut self, secret: Secret) -> Self {
        self.0.push(Segment::Secret(secret));
        self
    }

    /// The text with every secret's value, for the adapter that sends it.
    #[must_use]
    pub fn expose(&self) -> String {
        self.0
            .iter()
            .map(|segment| match segment {
                Segment::Plain(text) => text.as_str(),
                Segment::Secret(secret) => secret.expose(),
            })
            .collect()
    }

    /// The text with every secret redacted.
    #[must_use]
    pub fn redacted(&self) -> String {
        self.0
            .iter()
            .map(|segment| match segment {
                Segment::Plain(text) => text.clone(),
                Segment::Secret(secret) => secret.redacted(),
            })
            .collect()
    }

    /// The pieces of the text.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.0
    }
}

/// Why a secret could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretError {
    /// No secret has the name.
    Missing {
        /// The name asked for.
        name: String,
    },
    /// The secret is given more than one way, so which is meant is unclear.
    Clashing {
        /// The name asked for.
        name: String,
    },
    /// The file the secret is named in could not be read.
    Unreadable {
        /// The name asked for.
        name: String,
        /// The file.
        path: String,
        /// Why it could not be read.
        reason: String,
    },
    /// Where the platform keeps the secret could not be read.
    Unavailable {
        /// The name asked for.
        name: String,
        /// Why it could not be read.
        reason: String,
    },
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { name } => write!(
                f,
                "no secret is named {name}; set it where this platform keeps secrets"
            ),
            Self::Clashing { name } => write!(
                f,
                "{name} is given more than one way, among {name}, {name}_FILE and the secrets directory; keep one"
            ),
            Self::Unreadable { name, path, reason } => {
                write!(
                    f,
                    "{name} is named in {path}, which could not be read: {reason}"
                )
            }
            Self::Unavailable { name, reason } => write!(
                f,
                "{name} could not be read where this platform keeps secrets: {reason}"
            ),
        }
    }
}

/// Where secrets are read: the environment on a runner, a platform's secrets
/// on a serverless platform.
pub trait Secrets: Sync {
    /// The secret named `name`.
    fn secret(&self, name: &str) -> impl Future<Output = Result<Secret, SecretError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token() -> Secret {
        Secret::new("HERALD_DISCORD_TOKEN", "hunter2")
    }

    #[test]
    fn secrets_are_equal_by_their_name_and_their_whole_value() {
        assert_eq!(token(), token());
        assert_ne!(token(), Secret::new("HERALD_DISCORD_TOKEN", "hunter3"));
        assert_ne!(token(), Secret::new("HERALD_DISCORD_TOKEN", "hunter"));
        assert_ne!(token(), Secret::new("OTHER", "hunter2"));
    }

    #[test]
    fn a_secret_shows_its_name_and_never_its_value() {
        let secret = token();
        assert_eq!(secret.name(), "HERALD_DISCORD_TOKEN");
        assert_eq!(secret.expose(), "hunter2");
        assert_eq!(format!("{secret:?}"), "«secret:HERALD_DISCORD_TOKEN»");
        assert_eq!(secret.redacted(), "«secret:HERALD_DISCORD_TOKEN»");
    }

    #[test]
    fn a_text_exposes_its_secrets_only_when_asked() {
        let text = SecretText::plain("Bot ").then_secret(token()).then("!");
        assert_eq!(text.expose(), "Bot hunter2!");
        assert_eq!(text.redacted(), "Bot «secret:HERALD_DISCORD_TOKEN»!");
        assert!(!format!("{text:?}").contains("hunter2"));
        assert_eq!(text.segments().len(), 3);
    }

    #[test]
    fn a_secret_alone_is_a_text() {
        let text = SecretText::secret(token());
        assert_eq!(text.expose(), "hunter2");
        assert_eq!(text.redacted(), "«secret:HERALD_DISCORD_TOKEN»");
        assert_eq!(SecretText::default().expose(), "");
    }

    #[test]
    fn a_missing_secret_names_itself_and_the_fix() {
        let error = SecretError::Missing {
            name: "HERALD_DISCORD_TOKEN".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "no secret is named HERALD_DISCORD_TOKEN; set it where this platform keeps secrets"
        );
    }

    #[test]
    fn a_clashing_or_unreadable_secret_names_itself_and_the_fix() {
        let clashing = SecretError::Clashing {
            name: "TOKEN".to_owned(),
        };
        assert_eq!(
            clashing.to_string(),
            "TOKEN is given more than one way, among TOKEN, TOKEN_FILE and the secrets directory; keep one"
        );
        let unreadable = SecretError::Unreadable {
            name: "TOKEN".to_owned(),
            path: "/run/secrets/token".to_owned(),
            reason: "permission denied".to_owned(),
        };
        assert_eq!(
            unreadable.to_string(),
            "TOKEN is named in /run/secrets/token, which could not be read: permission denied"
        );
        let unavailable = SecretError::Unavailable {
            name: "TOKEN".to_owned(),
            reason: "the vault did not answer".to_owned(),
        };
        assert_eq!(
            unavailable.to_string(),
            "TOKEN could not be read where this platform keeps secrets: the vault did not answer"
        );
    }
}
