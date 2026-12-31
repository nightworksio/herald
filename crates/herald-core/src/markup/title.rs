//! What is taken out of Markdown before Lunarlight reads it.

use std::borrow::Cow;

/// What opens a link's title, and what closes it.
const TITLES: [(char, char); 3] = [('"', '"'), ('\'', '\''), ('(', ')')];

/// `markdown` without the blanks that end a line where a link's title may
/// be open: the parser Lunarlight reads Markdown with panics on them, and
/// leaves them out of a title it reads.
///
/// A title may be open from a mark that opens one, after a blank and after
/// a `](` of its paragraph, to the mark that closes it. That is every
/// title, and text that is none: there a hard break written as two spaces
/// is a soft one.
pub(crate) fn trimmed(markdown: &str) -> Cow<'_, str> {
    if !markdown.contains("](") {
        return Cow::Borrowed(markdown);
    }
    let mut kept = String::with_capacity(markdown.len());
    let mut open = Open::default();
    for line in markdown.split_inclusive(['\n', '\r']) {
        let text = line.trim_end_matches(['\n', '\r']);
        let shown = text.trim_end_matches([' ', '\t']);
        let ends_the_last = line == "\n" && kept.ends_with('\r');
        if shown.is_empty() && !ends_the_last {
            open = Open::default();
        }
        open.read(text);
        kept.push_str(if open.titles == [false; 3] {
            text
        } else {
            shown
        });
        kept.push_str(line.strip_prefix(text).unwrap_or_default());
    }
    Cow::Owned(kept)
}

/// What may be open at a place of a paragraph.
#[derive(Default)]
struct Open {
    /// Whether a `](` was read.
    link: bool,
    /// Whether a title of each of [`TITLES`] may be open.
    titles: [bool; 3],
}

impl Open {
    /// Reads `line`, one of the paragraph's, without its end.
    fn read(&mut self, line: &str) {
        let mut before = Some(' ');
        for mark in line.chars() {
            self.link |= before == Some(']') && mark == '(';
            for (open, (opens, closes)) in self.titles.iter_mut().zip(TITLES) {
                if mark == opens && matches!(before, Some(' ' | '\t' | '>')) {
                    *open = self.link;
                } else if mark == closes && before != Some('\\') {
                    *open = false;
                }
            }
            before = ((before, mark) != (Some('\\'), '\\')).then_some(mark);
        }
    }
}

#[cfg(test)]
mod tests;
