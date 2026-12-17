use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_http::Request;
use lunarlight_redact::{Keys, Learned, Redactor};
use lunarlight_secret::{Secret, redaction};

/// The name the whole of a text is withheld under where the values held
/// could not be looked for in it.
const UNSCRUBBED: &str = "unscrubbed";

/// The key whose value in herald's config is the name of a secret, as
/// `{ secret = "NAME" }` writes it.
const SECRET_KEY: &str = "secret";

/// What scrubs every secret value herald resolves or sends, knowing none
/// yet: each is written as `[REDACTED:NAME]` wherever herald writes, found
/// by its value, and left as it is where it is shorter than `shortest`
/// characters. A credential under a key that names one, or of a shape a
/// credential takes, is withheld as well, known or not; the name under a
/// `secret` key, and a `[REDACTED:NAME]` marker, are left where they stand
/// alone. What a secret's resolving or a request's sending makes known, a
/// token minted at run time among them, is known to every clone (ADR-0007,
/// ADR-0089).
#[must_use]
pub fn scrubber(shortest: NonZeroUsize) -> Learned {
    let rules = Redactor::builder()
        .named_known(true)
        .references(Keys::none().named(&[SECRET_KEY]));
    Learned::new(rules, shortest)
}

/// What a run shows a person on purpose, a link signed for them or a token
/// made for them, which its output leaves where it stands alone, as
/// [`Scrubs::scrubbed_handing`] leaves it. Its clones share what is handed.
#[derive(Debug, Clone, Default)]
pub struct Handed(Arc<Mutex<Vec<Secret<String>>>>);

impl Handed {
    /// `value` handed, where it is not blank.
    pub fn hand(&self, value: &str) {
        if !value.trim().is_empty() {
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(Secret::new(value.to_owned()));
        }
    }

    /// Every value handed.
    #[must_use]
    pub fn all(&self) -> Vec<Secret<String>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// What herald asks of the values it learned.
pub trait Scrubs {
    /// Every secret `request` carries in its URL or a header held until it
    /// can no longer be valid, as [`Learned::sent`] holds each.
    fn sent_in(&self, request: &Request);

    /// `text` with each value held of at least the shortest length written
    /// as `[REDACTED:NAME]`; the whole text withheld, as
    /// `[REDACTED:unscrubbed]`, where the values could not be looked for.
    fn scrubbed(&self, text: &str) -> String;

    /// The same as [`Scrubs::scrubbed`], leaving each of `handed`, a value
    /// herald shows a person on purpose, where it stands alone, as
    /// [`Redactor::handing`] leaves it.
    fn scrubbed_handing(&self, text: &str, handed: &[Secret<String>]) -> String;
}

impl Scrubs for Learned {
    fn sent_in(&self, request: &Request) {
        self.sent(&request.url);
        for (_, text) in &request.headers {
            self.sent(text);
        }
    }

    fn scrubbed(&self, text: &str) -> String {
        self.scrubbed_handing(text, &[])
    }

    fn scrubbed_handing(&self, text: &str, handed: &[Secret<String>]) -> String {
        self.redactor()
            .and_then(|redactor| redactor.handing(handed))
            .map_or(redaction(Some(UNSCRUBBED)), |redactor| {
                redactor.text(text).into_owned()
            })
    }
}

#[cfg(test)]
mod tests;
