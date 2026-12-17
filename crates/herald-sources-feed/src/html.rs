use herald_core::escaped;
use lunarlight_markdown::Limits;
use lunarlight_markdown::html::text_flattened;

/// `html` as Markdown, as Lunarlight's HTML reader writes it: paragraphs,
/// headings, emphasis, code, lists, quotes and links to the web or mail
/// kept; scripts, styles and every other element that shows nothing left
/// out with what they hold; and the text escaped so that nothing in it
/// reads as markup, each carriage return in it a space, as CSS shows one.
/// HTML nested more than 128 deep is shown as its plain text.
#[must_use]
pub fn markdown(html: &str) -> String {
    within(html, html.len())
}

/// `html` as [`markdown`] writes it, read within `bytes` bytes and 128
/// deep; past them, its plain text, every word of it, shown as it is.
pub(crate) fn within(html: &str, bytes: usize) -> String {
    let limits = Limits::default().bytes(bytes);
    lunarlight_markdown::html::markdown(html, limits)
        .unwrap_or_else(|_| escaped(&text_flattened(html, limits.most_depth())))
}

/// `html` as one line of plain text: every word of it, its references
/// resolved, read 128 deep and beside the deepest element past that.
pub(crate) fn plain(html: &str) -> String {
    one_line(&text_flattened(html, Limits::default().most_depth()))
}

/// The words of `text` on one line, a space between each.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests;
