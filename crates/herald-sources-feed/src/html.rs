use herald_core::escaped;
use lunarlight_markdown::Limits;

use crate::entity::decoded;

/// Elements whose content is never text: it is dropped with them.
const DROPPED: [&str; 8] = [
    "script", "style", "template", "iframe", "object", "noscript", "svg", "head",
];
/// Elements that end a paragraph.
const BLOCKS: [&str; 15] = [
    "p",
    "div",
    "section",
    "article",
    "header",
    "footer",
    "figure",
    "figcaption",
    "table",
    "tr",
    "dl",
    "dt",
    "dd",
    "details",
    "summary",
];
/// How deep an entry's elements are read into Markdown.
const DEPTH: usize = 128;

/// One piece of HTML.
#[derive(Debug, PartialEq, Eq)]
enum Token<'a> {
    Text(&'a str),
    Open(String),
    Close(String),
}

/// The pieces of `html`: text, opening tags and closing tags. Comments, declarations and the content of every dropped
/// element are left out, and a `<` that opens no tag is text.
fn tokens(html: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            tokens.push(Token::Text(rest));
            break;
        };
        let (text, from) = rest.split_at(at);
        if !text.is_empty() {
            tokens.push(Token::Text(text));
        }
        rest = if let Some(after) = from.strip_prefix("<!--") {
            after
                .find("-->")
                .map_or("", |end| after.get(end + 3..).unwrap_or_default())
        } else if from.starts_with("<!") || from.starts_with("<?") {
            from.find('>')
                .map_or("", |end| from.get(end + 1..).unwrap_or_default())
        } else if let Some((token, after)) = tag(from) {
            let dropped = match &token {
                Token::Open(name) if DROPPED.contains(&name.as_str()) => Some(name.clone()),
                _ => None,
            };
            tokens.push(token);
            match dropped {
                Some(name) => skipped(after, &name),
                None => after,
            }
        } else {
            tokens.push(Token::Text("<"));
            from.get(1..).unwrap_or_default()
        };
    }
    tokens
}

/// What follows the closing tag of `name` in `html`, or nothing where it
/// never closes. The tag's name is matched without regard to case, and
/// nothing is copied, so a document of many dropped elements is read once.
fn skipped<'a>(html: &'a str, name: &str) -> &'a str {
    html.match_indices("</")
        .map(|(close, _)| close)
        .find(|close| {
            html.as_bytes()
                .get(close + 2..close + 2 + name.len())
                .is_some_and(|candidate| candidate.eq_ignore_ascii_case(name.as_bytes()))
        })
        .and_then(|close| html.get(close..))
        .and_then(|rest| rest.find('>').and_then(|end| rest.get(end + 1..)))
        .unwrap_or_default()
}

fn name_end(text: &str) -> usize {
    text.find(|character: char| !character.is_ascii_alphanumeric() && character != '-')
        .unwrap_or(text.len())
}

/// The tag `html` starts with, and what follows it. A tag ends before the
/// next `<` outside a quoted value, so one never closed is text, found by
/// reading only that far.
fn tag(html: &str) -> Option<(Token<'_>, &str)> {
    let bound = tag_bound(html);
    let (token, after) = tag_within(html.get(..bound)?)?;
    let read = bound - after.len();
    Some((token, html.get(read..)?))
}

/// Where the tag `html` starts with can end at the latest: the next `<`
/// outside a quoted value, or the end of `html`.
fn tag_bound(html: &str) -> usize {
    let mut quote = None;
    for (at, byte) in html.bytes().enumerate().skip(1) {
        match quote {
            None if byte == b'<' => return at,
            None if matches!(byte, b'"' | b'\'') => quote = Some(byte),
            Some(open) if byte == open => quote = None,
            _ => {}
        }
    }
    html.len()
}

/// The tag `html` starts with and ends within, and what of `html` follows it.
/// Its attributes are read past, a quoted value whole.
fn tag_within(html: &str) -> Option<(Token<'_>, &str)> {
    let body = html.get(1..)?;
    let (closing, body) = match body.strip_prefix('/') {
        Some(body) => (true, body),
        None => (false, body),
    };
    if !body.starts_with(|character: char| character.is_ascii_alphabetic()) {
        return None;
    }
    let end = name_end(body);
    let name = body.get(..end)?.to_ascii_lowercase();
    let mut rest = body.get(end..)?;
    loop {
        rest = rest
            .trim_start_matches(|character: char| character.is_whitespace() || character == '/');
        if let Some(after) = rest.strip_prefix('>') {
            let token = if closing {
                Token::Close(name)
            } else {
                Token::Open(name)
            };
            return Some((token, after));
        }
        if rest.is_empty() {
            return None;
        }
        let end = rest
            .find(|character: char| {
                character.is_whitespace() || matches!(character, '=' | '>' | '/')
            })
            .unwrap_or(rest.len());
        if end == 0 {
            rest = rest.get(1..)?;
            continue;
        }
        rest = rest.get(end..)?.trim_start();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after
                .chars()
                .next()
                .filter(|first| matches!(first, '"' | '\''));
            rest = if let Some(quote) = quote {
                let inner = after.get(1..)?;
                inner
                    .find(quote)
                    .map_or("", |close| inner.get(close + 1..).unwrap_or_default())
            } else {
                let close = after
                    .find(|character: char| character.is_whitespace() || character == '>')
                    .unwrap_or(after.len());
                after.get(close..)?
            };
        }
    }
}

/// `html` as Markdown, as Lunarlight's HTML reader writes it: paragraphs,
/// headings, emphasis, code, lists, quotes and links to the web or mail
/// kept; scripts, styles and every other element that shows nothing left
/// out with what they hold; and the text escaped so that nothing in it
/// reads as markup, each carriage return in it a space, as CSS shows one.
/// HTML nested more than 128 deep is shown as its [`plain`] text.
#[must_use]
pub fn markdown(html: &str) -> String {
    within(html, html.len())
}

/// `html` as [`markdown`] writes it, read within `bytes` bytes and 128
/// deep; past them, its [`plain`] text, shown as it is.
pub(crate) fn within(html: &str, bytes: usize) -> String {
    lunarlight_markdown::html::markdown(html, Limits::new().bytes(bytes).depth(DEPTH)).map_or_else(
        |_| escaped(&plain(html)),
        |markdown| markdown.replace('\r', " "),
    )
}

/// `html` as one line of plain text: its tags left out, its references
/// resolved, and its whitespace collapsed.
pub(crate) fn plain(html: &str) -> String {
    let text: Vec<String> = tokens(html)
        .into_iter()
        .filter_map(|token| match token {
            Token::Text(text) => Some(decoded(text).into_owned()),
            Token::Open(name) | Token::Close(name) => {
                (name == "br" || BLOCKS.contains(&name.as_str())).then(|| " ".to_owned())
            }
        })
        .collect();
    text.concat()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests;
