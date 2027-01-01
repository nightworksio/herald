use lunarlight_markdown::chat::Part;

use crate::markup::Text;
use crate::markup::title::trimmed;
use crate::profile::{Markup, Measure};
use crate::symbols::Symbols;

/// How long each part of a chunked text may be, and how length is counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    /// How length is counted.
    pub measure: Measure,
    /// The longest first part.
    pub first: usize,
    /// The longest of every later part.
    pub rest: usize,
}

impl Room {
    /// Whether `text` fits it, as the first part where `first`.
    #[must_use]
    pub fn fits(&self, text: &Text, first: bool) -> bool {
        text.size(self.measure) <= if first { self.first } else { self.rest }
    }
}

/// `markdown` in `markup`, cut into parts that each fit `room`, as
/// Lunarlight cuts a chat's text: between blocks where it can, then
/// between the blocks in a list or a quote, then at a line, a word and a
/// grapheme. There is always at least one part.
#[must_use]
pub fn chunk(markdown: &str, markup: Markup, room: Room) -> Vec<Text> {
    markup
        .spelled(Symbols::DEFAULT)
        .profile()
        .length(room.measure, room.rest)
        .first(room.first)
        .chunk_or_literal(&trimmed(markdown))
        .into_written()
}

/// `markdown` cut as [`chunk`] cuts it, written with `symbols` where the
/// markup has no markup of its own, each part one `fits` holds for as the
/// first part or a later one.
#[must_use]
pub(crate) fn chunk_in(
    markdown: &str,
    markup: Markup,
    symbols: Symbols,
    fits: &dyn Fn(&Text, bool) -> bool,
) -> Vec<Text> {
    markup
        .spelled(symbols)
        .profile()
        .chunk_fitting_or_literal(&trimmed(markdown), |text, part| {
            fits(text, part == Part::First)
        })
        .into_written()
}

#[cfg(test)]
mod tests;
