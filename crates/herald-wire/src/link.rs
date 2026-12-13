//! An answer's `Link` header read as Lunarlight reads one as it is
//! written (ADR-0143): its links split at the commas outside a target's
//! `<…>` and outside a quoted string, a link written otherwise passed over,
//! each link's parameters read by name in any case, the first `rel` alone
//! counted, and `rel` a list of relation types compared in any case. A
//! listing's next page is the target of the first link whose `rel` lists
//! `next` (ADR-0128).

use herald_ports::Response;
use lunarlight_http::{Headers, WrittenLink};

/// The header an answer names its links in.
pub const LINK: &str = "link";

/// The relation type of a listing's next page.
pub const NEXT: &str = "next";

/// A link a `Link` header names: its target, as written between `<` and
/// `>`, and what it is to the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link<'h> {
    /// The target, as written between `<` and `>`.
    pub target: &'h str,
    written: WrittenLink,
}

impl Link<'_> {
    /// Whether the link's `rel` lists the relation type `relation`, case
    /// aside.
    #[must_use]
    pub fn relates(&self, relation: &str) -> bool {
        self.written.is(relation)
    }
}

/// The target of the first link `answer`'s `Link` field lines name, in
/// their order, whose `rel` lists `next`: whether a listing goes on.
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

/// The links `header`, a `Link` field value, names, in its order. A part
/// of it that is no link is passed over, and a field longer, or holding
/// more links, than Lunarlight reads names none.
pub fn links(header: &str) -> impl Iterator<Item = Link<'_>> {
    lunarlight_http::Link::parse_as_written(header)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|written| {
            let target = written.target_unchecked().expose();
            let at = header.find(target.as_str())?;
            Some(Link {
                target: header.get(at..at.checked_add(target.len())?)?,
                written,
            })
        })
}

/// The page after the one a listing's answer is, as its `Link` header
/// names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextPage {
    /// The URL of the next page: the target of the first `next` link,
    /// resolved against the page's URL, at the page's origin.
    At(String),
    /// A next page herald does not follow: the target of the first `next`
    /// link is no URL a client sends as it is written, or it is at another
    /// origin than the page, or the `Link` fields are longer, or hold more
    /// links, than Lunarlight reads.
    Unfollowed,
}

/// The page after `answer`, the answer to the page asked for at `page`,
/// read as Lunarlight reads a next page as written (ADR-0128, ADR-0143);
/// none where no link is `next`, which ends the listing.
#[must_use]
pub fn next_page(answer: &Response, page: &str) -> Option<NextPage> {
    let linked = answer
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(LINK))
        .cloned();
    let answer = lunarlight_http::Response::new(answer.status, Headers::received(linked), []);
    match answer.next_page_as_written(page) {
        Ok(None) => None,
        Ok(Some(lunarlight_http::NextPage::At(url))) => {
            Some(NextPage::At(url.expose().as_str().to_owned()))
        }
        Ok(Some(_)) | Err(_) => Some(NextPage::Unfollowed),
    }
}

#[cfg(test)]
mod tests;
