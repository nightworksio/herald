pub use lunarlight_markdown::chat::Message as Text;
pub use lunarlight_markdown::escaped;

use crate::profile::Markup;
use crate::symbols::Symbols;

/// `markdown` in `markup`.
///
/// Whatever the Markdown says, the result mentions no one and links nowhere it
/// does not show: raw HTML is shown as text, a link to anything but the web or
/// mail keeps only its text, a link shows its URL, every URL is
/// percent-encoded past what could close it, and an `@` cannot start a
/// mention. Markdown Lunarlight refuses to read is shown as it is.
#[must_use]
pub fn convert(markdown: &str, markup: Markup) -> Text {
    markup
        .spelled(Symbols::DEFAULT)
        .profile()
        .convert_or_literal(&title::trimmed(markdown))
        .into_written()
}

/// `text` shown literally in `markup`: nothing in it is read as markup, a
/// mention or a link. For a title or a name placed where markup is read.
#[must_use]
pub fn literal(text: &str, markup: Markup) -> Text {
    markup.spelled(Symbols::DEFAULT).profile().literal(text)
}

#[cfg(test)]
pub(crate) mod inert;
#[cfg(test)]
mod tests;
pub(crate) mod title;
