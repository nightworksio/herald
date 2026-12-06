use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};
use unicode_segmentation::UnicodeSegmentation;

use crate::markup::{EXTENSIONS, Text, convert_in};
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
        size(text, self.measure) <= if first { self.first } else { self.rest }
    }
}

/// `markdown` in `markup`, cut into parts that each fit `room`: at a block
/// where it can, then at a line, a word and a grapheme. A code block cut in two
/// is fenced again on both sides. There is always at least one part.
#[must_use]
pub fn chunk(markdown: &str, markup: Markup, room: Room) -> Vec<Text> {
    chunk_in(markdown, markup, Symbols::DEFAULT, &|text, first| {
        room.fits(text, first)
    })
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
    let fits = |text: &str, first: bool| fits(&convert_in(text, markup, symbols), first);
    let anywhere = |text: &str| fits(text, true) && fits(text, false);
    let pieces: Vec<String> = blocks(markdown)
        .into_iter()
        .flat_map(|block| {
            if anywhere(&block) {
                vec![block]
            } else if let Some((open, close, code)) = fenced(&block) {
                let fenced = |open: &str| {
                    let wrap = |piece: &str| format!("{open}\n{piece}\n{close}");
                    let pieces: Vec<String> =
                        split(&code, &|piece| anywhere(&wrap(piece)), Level::Lines)
                            .iter()
                            .map(|piece| wrap(piece))
                            .collect();
                    let whole = pieces.iter().all(|piece| anywhere(piece));
                    (pieces, whole)
                };
                match fenced(&open) {
                    (pieces, true) => pieces,
                    _ => fenced(&close).0,
                }
            } else {
                split(&block, &anywhere, Level::Lines)
            }
        })
        .collect();
    let mut parts: Vec<String> = Vec::new();
    let mut current: Option<String> = None;
    for piece in pieces {
        let first = parts.is_empty();
        current = Some(match current {
            Some(text) if fits(&format!("{text}\n\n{piece}"), first) => {
                format!("{text}\n\n{piece}")
            }
            Some(text) => {
                parts.push(text);
                piece
            }
            None => piece,
        });
    }
    parts.extend(current);
    if parts.is_empty() {
        parts.push(String::new());
    }
    parts
        .iter()
        .map(|part| convert_in(part, markup, symbols))
        .collect()
}

/// The length of `text` as `measure` counts it, its HTML included.
#[must_use]
pub fn size(text: &Text, measure: Measure) -> usize {
    let count = |text: &str| match measure {
        Measure::Chars => text.chars().count(),
        Measure::Bytes => text.len(),
    };
    count(&text.body) + text.html.as_deref().map_or(0, count)
}

fn blocks(markdown: &str) -> Vec<String> {
    let mut depth = 0usize;
    let mut start = None;
    let mut blocks = Vec::new();
    for (event, range) in Parser::new_ext(markdown, EXTENSIONS).into_offset_iter() {
        match event {
            Event::Start(_) => {
                if depth == 0 {
                    start = Some(range.start);
                }
                depth += 1;
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    blocks.extend(
                        start
                            .take()
                            .and_then(|start| markdown.get(start..range.end)),
                    );
                }
            }
            _ => {
                if depth == 0 {
                    blocks.extend(markdown.get(range));
                }
            }
        }
    }
    blocks
        .into_iter()
        .map(str::trim)
        .filter(|block| !block.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn fenced(block: &str) -> Option<(String, String, String)> {
    let first = Parser::new_ext(block, EXTENSIONS).next();
    if !matches!(
        first,
        Some(Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))))
    ) {
        return None;
    }
    let (open, rest) = block.split_once('\n')?;
    let marker = ["```", "~~~"]
        .into_iter()
        .find(|marker| open.starts_with(marker))?;
    let code = rest
        .strip_suffix(marker)
        .unwrap_or(rest)
        .trim_end_matches('\n');
    Some((open.to_owned(), marker.to_owned(), code.to_owned()))
}

#[derive(Clone, Copy)]
enum Level {
    Lines,
    Words,
    Graphemes,
    Chars,
}

impl Level {
    fn units(self, text: &str) -> Vec<&str> {
        match self {
            Self::Lines => text.split('\n').collect(),
            Self::Words => text.split(' ').collect(),
            Self::Graphemes => text.graphemes(true).collect(),
            Self::Chars => text
                .char_indices()
                .filter_map(|(index, character)| text.get(index..index + character.len_utf8()))
                .collect(),
        }
    }

    fn separator(self) -> &'static str {
        match self {
            Self::Lines => "\n",
            Self::Words => " ",
            Self::Graphemes | Self::Chars => "",
        }
    }

    fn finer(self) -> Option<Self> {
        match self {
            Self::Lines => Some(Self::Words),
            Self::Words => Some(Self::Graphemes),
            Self::Graphemes => Some(Self::Chars),
            Self::Chars => None,
        }
    }
}

/// `text` cut at `level`, then finer where a unit alone does not fit, into
/// the fewest pieces that each fit, each holding as many units as it can.
fn split(text: &str, fits: &dyn Fn(&str) -> bool, level: Level) -> Vec<String> {
    let units = level.units(text);
    let separator = level.separator();
    let joined = |head: Option<&str>, run: &[&str]| {
        let run = run.join(separator);
        head.map_or_else(|| run.clone(), |head| format!("{head}{separator}{run}"))
    };
    let mut pieces = Vec::new();
    let mut current: Option<String> = None;
    let mut start = 0;
    for _ in 0..2 * units.len() {
        let Some(unit) = units.get(start) else {
            break;
        };
        let rest = units.get(start..).unwrap_or_default();
        let most = longest(rest.len(), &|count| {
            fits(&joined(
                current.as_deref(),
                rest.get(..count).unwrap_or_default(),
            ))
        });
        if most > 0 {
            current = Some(joined(
                current.as_deref(),
                rest.get(..most).unwrap_or_default(),
            ));
            start += most;
        } else if let Some(previous) = current.take() {
            pieces.push(previous);
        } else {
            match level.finer() {
                Some(finer) => {
                    let mut finer_pieces = split(unit, fits, finer);
                    current = finer_pieces.pop();
                    pieces.extend(finer_pieces);
                }
                None => current = Some((*unit).to_owned()),
            }
            start += 1;
        }
    }
    pieces.extend(current);
    pieces
}

/// The most of `available` units for which `fits` holds, where it holds for
/// every count up to one it fails at: found by doubling, then halving, so
/// each try measures at most about twice what fits.
fn longest(available: usize, fits: &dyn Fn(usize) -> bool) -> usize {
    let mut good = 0;
    let mut bad = None;
    for doubling in 0..usize::BITS {
        if good == available {
            break;
        }
        let probe = good.saturating_add(1 << doubling).min(available);
        if fits(probe) {
            good = probe;
        } else {
            bad = Some(probe);
            break;
        }
    }
    let Some(mut bad) = bad else {
        return good;
    };
    for _ in 0..usize::BITS {
        if bad - good <= 1 {
            break;
        }
        let middle = good + (bad - good) / 2;
        if fits(middle) {
            good = middle;
        } else {
            bad = middle;
        }
    }
    good
}

#[cfg(test)]
mod tests;
