//! An answer's `Link` header read as RFC 8288 writes it: its links split at
//! the commas outside a target's `<…>` and outside a quoted string, each
//! link's parameters read by name in any case, the first `rel` alone
//! counted, and `rel` a list of relation types split at spaces and compared
//! in any case. A listing's next page is the target of the first link whose
//! `rel` lists `next` (ADR-0128).

use std::borrow::Cow;

use herald_ports::Response;

/// The header an answer names its links in.
pub const LINK: &str = "link";

/// The relation type of a listing's next page.
pub const NEXT: &str = "next";

/// A link a `Link` header names: its target, as written between `<` and
/// `>`, and its first `rel` parameter's value, unquoted, where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link<'h> {
    /// The target, as written between `<` and `>`.
    pub target: &'h str,
    rel: Option<Cow<'h, str>>,
}

impl Link<'_> {
    /// Whether the link's `rel` lists the relation type `relation`, case
    /// aside.
    #[must_use]
    pub fn relates(&self, relation: &str) -> bool {
        self.rel.as_deref().is_some_and(|rel| {
            rel.split_ascii_whitespace()
                .any(|listed| listed.eq_ignore_ascii_case(relation))
        })
    }
}

/// The target of the first link `answer`'s `Link` field lines name, in
/// their order, whose `rel` lists `next`: the next page of a listing.
#[must_use]
pub fn next(answer: &Response) -> Option<&str> {
    answer
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(LINK))
        .flat_map(|(_, value)| links(value))
        .find(|link| link.relates(NEXT))
        .map(|link| link.target)
}

/// The links `header`, a `Link` field value, names, in its order. A link
/// not written as `<target>` and `;`-led parameters is passed over up to
/// the next comma outside its target and outside a quoted string.
pub fn links(header: &str) -> impl Iterator<Item = Link<'_>> {
    let mut rest = header;
    std::iter::from_fn(move || {
        loop {
            rest = rest.trim_start_matches(|c| c == ',' || blank(c));
            if rest.is_empty() {
                return None;
            }
            if let Some((link, after)) = link(rest) {
                rest = after;
                return Some(link);
            }
            rest = past_link(rest);
        }
    })
}

/// The link `text` begins with, and what follows its closing comma, where
/// it is written as `<target>` and `;`-led parameters.
fn link(text: &str) -> Option<(Link<'_>, &str)> {
    let (target, mut rest) = text.strip_prefix('<')?.split_once('>')?;
    let mut rel = None;
    loop {
        rest = rest.trim_start_matches(blank);
        if rest.is_empty() {
            return Some((Link { target, rel }, rest));
        }
        if let Some(after) = rest.strip_prefix(',') {
            return Some((Link { target, rel }, after));
        }
        let (name, value, after) = param(rest.strip_prefix(';')?)?;
        if rel.is_none() && name.eq_ignore_ascii_case("rel") {
            rel = Some(value);
        }
        rest = after;
    }
}

/// The parameter `text` begins with, after its `;`: its name, its value
/// (empty where it has none), unquoted, and what follows it.
fn param(text: &str) -> Option<(&str, Cow<'_, str>, &str)> {
    let text = text.trim_start_matches(blank);
    let end = text.find(|c| !token(c)).unwrap_or(text.len());
    let (name, rest) = text.split_at(end);
    if name.is_empty() {
        return None;
    }
    let rest = rest.trim_start_matches(blank);
    let Some(value) = rest.strip_prefix('=') else {
        return Some((name, Cow::Borrowed(""), rest));
    };
    let value = value.trim_start_matches(blank);
    if let Some(quoted) = value.strip_prefix('"') {
        let (value, after) = unquoted(quoted)?;
        return Some((name, value, after));
    }
    let end = value
        .find(|c| c == ';' || c == ',' || blank(c))
        .unwrap_or(value.len());
    let (value, after) = value.split_at(end);
    (!value.is_empty()).then_some((name, Cow::Borrowed(value), after))
}

/// The quoted string `text` holds after its opening quote, each escaped
/// character as itself, and what follows its closing quote; none where it
/// is not closed.
fn unquoted(text: &str) -> Option<(Cow<'_, str>, &str)> {
    let mut owned: Option<String> = None;
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => {
                let (value, after) = text.split_at(at);
                let value = owned.map_or(Cow::Borrowed(value), Cow::Owned);
                return Some((value, after.get(1..)?));
            }
            '\\' => {
                let before = text.get(..at)?;
                let (_, escaped) = chars.next()?;
                owned.get_or_insert_with(|| before.to_owned()).push(escaped);
            }
            _ => {
                if let Some(owned) = owned.as_mut() {
                    owned.push(c);
                }
            }
        }
    }
    None
}

/// Where a character of a link passed over stands.
#[derive(Debug, Clone, Copy)]
enum Within {
    /// Outside a target and a quoted string.
    Link,
    /// Inside a `<…>` target.
    Target,
    /// Inside a quoted string.
    Quoted,
    /// After a backslash inside a quoted string.
    Escaped,
}

/// `text` from the comma that ends the link it begins with: the first
/// outside a `<…>` target and outside a quoted string; nothing where none
/// does.
fn past_link(text: &str) -> &str {
    let mut within = Within::Link;
    for (at, c) in text.char_indices() {
        within = match (within, c) {
            (Within::Link, ',') => return text.get(at..).unwrap_or_default(),
            (Within::Link, '<') => Within::Target,
            (Within::Link, '"') | (Within::Escaped, _) => Within::Quoted,
            (Within::Target, '>') | (Within::Quoted, '"') => Within::Link,
            (Within::Quoted, '\\') => Within::Escaped,
            _ => within,
        };
    }
    ""
}

/// Whether `c` is optional whitespace, a space or a tab.
const fn blank(c: char) -> bool {
    matches!(c, ' ' | '\t')
}

/// Whether `c` may be part of a token, as RFC 9110 writes one.
const fn token(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '!' | '#'
                | '$'
                | '%'
                | '&'
                | '\''
                | '*'
                | '+'
                | '-'
                | '.'
                | '^'
                | '_'
                | '`'
                | '|'
                | '~'
        )
}

#[cfg(test)]
mod tests;
