use std::num::NonZeroUsize;

use lunarlight_http::Request;
use lunarlight_redact::{Keys, Learned, Redactor};
use lunarlight_secret::redaction;

/// The name the whole of a text is withheld under where the values held
/// could not be looked for in it.
const UNSCRUBBED: &str = "unscrubbed";

/// What scrubs every secret value herald resolves or sends, knowing none
/// yet: each is written as `[REDACTED:NAME]` wherever herald writes, found
/// by its value alone, and left as it is where it is shorter than
/// `shortest` characters. What a secret's resolving or a request's sending
/// makes known, a token minted at run time among them, is known to every
/// clone (ADR-0007, ADR-0089).
#[must_use]
pub fn scrubber(shortest: NonZeroUsize) -> Learned {
    let rules = Redactor::builder()
        .named_known(true)
        .keys(Keys::none())
        .shapes(Vec::new());
    Learned::new(rules, shortest)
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
}

impl Scrubs for Learned {
    fn sent_in(&self, request: &Request) {
        self.sent(&request.url);
        for (_, text) in &request.headers {
            self.sent(text);
        }
    }

    fn scrubbed(&self, text: &str) -> String {
        self.redactor()
            .map_or(redaction(Some(UNSCRUBBED)), |redactor| {
                redactor.text(text).into_owned()
            })
    }
}

#[cfg(test)]
mod tests;
